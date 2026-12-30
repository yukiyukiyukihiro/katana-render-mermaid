from __future__ import annotations
from native_producer_fixtures import provide_rtk
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import native_cli_build_bindings as bindings
import cargo_capacity_guard_native_cli_observation as guard

class JustEnvironmentTests(unittest.TestCase):
    def setUp(self) -> None:
        provide_rtk(self)

    def test_exact_environment_overlay_and_no_parent_mutation(self) -> None:
        base = {"PATH": os.environ["PATH"], "HOME": os.environ["HOME"], "SHLVL": "0"}
        original = dict(base)
        root = Path.cwd().resolve()
        child = bindings.guard_environment(base, root)
        self.assertEqual(base, original)
        self.assertEqual(child["PWD"], str(root))
        self.assertEqual(child["SHLVL"], "0")
        self.assertEqual(set(child) - set(base), {"PWD", "_"})

    def test_nonempty_just_selectors_and_different_rustflags_reject(self) -> None:
        for key in (*guard.EMPTY_JUST_ENVIRONMENT_KEYS, "RUSTFLAGS"):
            with self.subTest(key=key), patch.dict(os.environ, {key: "not-empty"}), \
                    self.assertRaises(RuntimeError):
                bindings.base_environment([])

    def test_environment_pins_only_passed_values_and_fixed_capacity_paths(self) -> None:
        environment = bindings.base_environment(["/unit/protected"])
        self.assertEqual(environment["CARGO"], " ".join(guard.cargo_proxy_command(environment)))
        self.assertEqual(environment["CARGO_BUILD_JOBS"], guard.JUST_DEFAULT_CONCURRENCY)
        self.assertEqual(environment["TEST_THREADS"], guard.JUST_DEFAULT_CONCURRENCY)
        self.assertEqual(environment["RUSTFLAGS"], "-D warnings")
        self.assertEqual(json.loads(environment["CARGO_CAPACITY_PROTECTED_REFS"]), ["/unit/protected"])
        self.assertTrue(all(environment[key] == "" for key in guard.EMPTY_JUST_ENVIRONMENT_KEYS))

    def test_ambient_just_job_and_cargo_overrides_do_not_change_managed_values(self) -> None:
        with patch.dict(os.environ, {"CARGO": "untrusted", "JOBS": "9", "TEST_THREADS": "7",
                                     "CARGO_BUILD_JOBS": "8"}):
            environment = bindings.base_environment([])
        self.assertEqual(environment["CARGO"], " ".join(guard.cargo_proxy_command(environment)))
        self.assertEqual(environment["CARGO_BUILD_JOBS"], guard.JUST_DEFAULT_CONCURRENCY)
        self.assertEqual(environment["TEST_THREADS"], guard.JUST_DEFAULT_CONCURRENCY)
        self.assertNotIn("JOBS", environment)

    def test_selected_rustup_toolchain_is_forwarded_to_managed_children(self) -> None:
        with patch.dict(os.environ, {"RUSTUP_TOOLCHAIN": "1.99.1"}):
            environment = bindings.base_environment([])
        self.assertEqual(environment["RUSTUP_TOOLCHAIN"], "1.99.1")

    def test_changed_just_export_defaults_are_rejected(self) -> None:
        text = (Path(__file__).resolve().parents[2] / "Justfile").read_text()
        changes = (
            ('NATIVE_JUST_EXECUTABLE := just_executable()', 'NATIVE_JUST_EXECUTABLE := "other"'),
            ('JOBS := env_var_or_default("JOBS", "2")', 'JOBS := env_var_or_default("JOBS", "3")'),
            ('export CARGO_BUILD_JOBS := JOBS', 'export CARGO_BUILD_JOBS := "3"'),
            ('export TEST_THREADS := env_var_or_default("TEST_THREADS", "2")',
             'export TEST_THREADS := env_var_or_default("TEST_THREADS", "3")'),
            ('export CARGO := env_var_or_default', 'CARGO := env_var_or_default'),
        )
        for original, replacement in changes:
            with self.subTest(original=original), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary).resolve()
                self.assertIn(original, text)
                (root / "Justfile").write_text(text.replace(original, replacement))
                with self.assertRaisesRegex(RuntimeError, "fixed Just route differs"):
                    bindings.validate_just(root)

    def test_extra_build_recipe_command_rejects_before_execution(self) -> None:
        source = Path(__file__).resolve().parents[2] / "Justfile"
        text = source.read_text()
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            (root / "Justfile").write_text(text)
            bindings.validate_just(root)
            proxy_route = 'CARGO := env_var_or_default("CARGO", RTK_PROXY_CMD + "cargo")\n'
            (root / "Justfile").write_text(text.replace(
                proxy_route,
                'CARGO := env_var_or_default("CARGO", RTK_CMD + "cargo")\n',
            ))
            with self.assertRaisesRegex(RuntimeError, "fixed Just route differs"):
                bindings.validate_just(root)
            (root / "Justfile").write_text(text)
            build_route = "    unset OLDPWD; {{CARGO_BUILD}} build -p katana-mermaid-score-cli\n"
            (root / "Justfile").write_text(text.replace(
                build_route,
                build_route + "    echo unexpected\n",
            ))
            with self.assertRaisesRegex(RuntimeError, "extra Just build command"):
                bindings.validate_just(root)
            host_route = (
                "rust-facts-host-prebuild: capacity-admission rust-facts-host-sources\n"
                "    bun scripts/mermaid/native-cli-rust-facts-host.ts prepare "
                "{{quote(REPO_ROOT)}} "
                '{{quote(REPO_ROOT + "/tmp/quality/rust-facts-host/current/receipt.json")}}\n'
            )
            (root / "Justfile").write_text(
                text.replace(host_route, host_route + "    echo unexpected\n")
            )
            with self.assertRaisesRegex(RuntimeError, "fixed Rust facts host prebuild route differs"):
                bindings.validate_just(root)
