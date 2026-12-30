from __future__ import annotations
import os
import shutil
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch
from cli_contract_fixture import Fixture
import cargo_capacity_guard_native_cli_observation as observation
from cargo_capacity_guard import _array, _object, _text


class AdmissionTests(unittest.TestCase):
    def test_controlled_process_records_actual_pid_argv_environment_and_raw(self) -> None:
        for fresh in (True, False):
            with self.subTest(fresh=fresh), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                if fresh:
                    fixture.cargo.write_text(fixture.cargo.read_text().replace("'fresh':False", "'fresh':True"))
                    fixture.request["cargo"] = observation.file_record(fixture.cargo)
                    fixture.save_request()
                code, output = fixture.run()
                self.assertEqual(code, 0, output["errors"])
                self.assertEqual(output["status"], "cargo-completed")
                self.assertIs(output["accepted"], False)
                self.assertIs(output["externalGroupClosureRequired"], True)
                self.assertNotIn("groupClosed", output)
                owned = _object(output["ownedCargo"], "owned")
                child = observation.parse_json((fixture.attempt / "child.json").read_bytes())
                # WHY: guardはRTK proxyを所有し、実Cargoはその子として別に確認する。
                self.assertNotEqual(owned["pid"], child["pid"])
                self.assertEqual(owned["parentPid"], os.getpid())
                self.assertEqual(child["parent"], owned["pid"])
                self.assertEqual(child["sid"], owned["sessionId"])
                self.assertEqual(child["pgid"], owned["processGroupId"])
                self.assertEqual(child["sid"], os.getsid(0))
                self.assertEqual(child["pgid"], os.getpgrp())
                self.assertEqual(owned["argv"], [*fixture.command, observation.JSON_FLAG])
                self.assertEqual(child["argv"], [str(fixture.cargo), *observation.BUILD_FLAGS,
                                                  observation.JSON_FLAG])
                child_environment = _object(child["environment"], "child environment")
                # macOSのPython fixture自身が追加する値は親から渡した環境と区別する。
                extras = set(child_environment) - set(fixture.environment)
                self.assertEqual(extras, set())
                self.assertEqual(owned["environment"], {key: child_environment[key] for key in fixture.environment})
                self.assertNotIn(observation.REQUEST_ENV, _object(child["environment"], "env"))
                self.assertEqual(owned["actualExit"], 0)
                self.assertIs(owned["reaped"], True)
                self.assertIs(owned["rawFdsClosed"], True)
                for key, filename in (("stdout", "cargo.stdout.raw"), ("stderr", "cargo.stderr.raw")):
                    self.assertEqual(owned[key], observation.file_record(fixture.attempt / filename))
                self.assertEqual(output["pinsBefore"], output["pinsAfter"])
                resolution_names = set()
                for query in _array(output["rustupResolutionQueries"], "Rustup resolution queries"):
                    evidence = _object(query, "Rustup resolution evidence")
                    record = _object(evidence["observation"], "Rustup resolution observation")
                    argv = [_text(item, "Rustup query argv") for item in _array(record["argv"], "query argv")]
                    name = argv[-1]
                    self.assertIn(name, {"cargo", "rustc"})
                    launcher = _object(fixture.request[name + "Launcher"], "Rustup launcher")
                    self.assertEqual(
                        argv,
                        [_text(launcher["resolvedPath"], "Rustup path"), "which", name],
                    )
                    stdout = _object(record["stdout"], "Rustup raw stdout")
                    self.assertEqual(
                        Path(_text(stdout["path"], "Rustup stdout path")).read_text(),
                        _text(_object(fixture.request[name], name)["path"], name + " path") + "\n",
                    )
                    resolution_names.add(name)
                self.assertEqual(resolution_names, {"cargo", "rustc"})
                with self.assertRaisesRegex(RuntimeError, "already consumed"):
                    fixture.admission()

    def test_request_shape_and_provenance_rejections_spawn_nothing(self) -> None:
        variants: list[tuple[str, object]] = [
            ("schema", "krr-native-cargo-observer-request-v1"), ("schema", "krr-native-cargo-observer-request-v2"),
            ("attemptToken", "b" * 64), ("cwd", "relative"), ("binaryPath", "/outside/krr"),
            ("target", "/outside/target"), ("sourceDigest", "b" * 64), ("environmentSha256", "b" * 64),
            ("issuedMonotonicNs", "0"), ("issuedMonotonicNs", True),
            ("expectedPackage", {"id": "other", "name": "katana-mermaid-score-cli", "manifestPath": "/outside"}),
            ("expectedTarget", {"name": "mermaid-score", "kind": ["lib"], "srcPath": "/outside"}),
            ("cargoLauncher", {"path": "/outside/cargo"}),
            ("unknown", 1),
        ]
        for key, value in variants:
            with self.subTest(key=key, value=value), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                fixture.request[key] = value
                fixture.save_request()
                with self.assertRaises((RuntimeError, OSError)):
                    fixture.admission()
                self.assertFalse((fixture.attempt / "child.json").exists())

    def test_native_admission_uses_the_pinned_rustup_launcher(self) -> None:
        for variation in ("parent-proxy-child-canonical", "wrong-child-path", "different-cargo", "bare-name", "wrapper"):
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                parent_tools = fixture.tools.parent / "parent-tools"
                parent_tools.mkdir()
                parent_cargo = parent_tools / "cargo"
                parent_cargo.write_text("#!/usr/bin/false\n")
                parent_cargo.chmod(0o700)
                parent_environment = {"PATH": str(parent_tools) + os.pathsep + os.defpath,
                                      "HOME": str(fixture.home)}
                if variation == "wrong-child-path":
                    fixture.environment["PATH"] = parent_environment["PATH"]
                    fixture.save_environment_proof()
                elif variation == "different-cargo":
                    fixture.command[0] = str(parent_cargo)
                elif variation == "bare-name":
                    fixture.command[0] = "cargo"
                elif variation == "wrapper":
                    fixture.command = [str(Path(shutil.which("rtk") or "").resolve()), "proxy", *fixture.command]
                with patch.dict(os.environ, parent_environment, clear=True):
                    if variation == "parent-proxy-child-canonical":
                        admission = observation.validate_request(fixture.root, fixture.command, fixture.full_environment)
                        self.assertEqual(admission.environment, fixture.environment)
                        self.assertNotEqual(Path(parent_cargo).resolve(), fixture.cargo.resolve())
                    else:
                        with self.assertRaises(RuntimeError):
                            observation.validate_request(fixture.root, fixture.command, fixture.full_environment)
                self.assertFalse((fixture.attempt / "child.json").exists())

    def test_request_ttl_pair_unknown_environment_and_wrapper_rejections(self) -> None:
        for variation in ("expired", "future", "missing-sha", "missing-path", "wrapper", "extra-flag",
                          "rustc", "launcher-resolution", "config"):
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                if variation in ("expired", "future"):
                    issued = time.monotonic_ns() + (1_000_000_000 if variation == "future" else -121_000_000_000)
                    fixture.request["issuedMonotonicNs"] = str(issued)
                    fixture.request["expiresMonotonicNs"] = str(issued + observation.REQUEST_TTL_NS)
                    fixture.save_request()
                elif variation == "missing-sha":
                    fixture.full_environment.pop(observation.REQUEST_SHA_ENV)
                elif variation == "missing-path":
                    fixture.full_environment.pop(observation.REQUEST_ENV)
                elif variation == "wrapper":
                    fixture.command = [str(Path(shutil.which("rtk") or "").resolve()), "proxy", *fixture.command]
                elif variation == "extra-flag":
                    fixture.command.append("--release")
                elif variation == "rustc":
                    fixture.full_environment["RUSTC_WRAPPER"] = "/arbitrary"
                elif variation == "launcher-resolution":
                    launcher = _object(fixture.request["cargoLauncher"], "Cargo launcher").copy()
                    launcher["resolutionArgv"] = [
                        _text(launcher["resolvedPath"], "Rustup path"), "which", "rustc"]
                    fixture.request["cargoLauncher"] = launcher
                    fixture.save_request()
                else:
                    config = fixture.home / ".cargo/config.toml"
                    config.parent.mkdir(parents=True)
                    config.write_text('[build]\nrustc-wrapper = "arbitrary"\n')
                with self.assertRaises((RuntimeError, OSError)):
                    fixture.admission()
                self.assertFalse((fixture.attempt / "child.json").exists())
