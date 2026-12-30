from __future__ import annotations
import hashlib
import json
import os
import tempfile
import unittest
from pathlib import Path
from cli_contract_fixture import Fixture
import cargo_capacity_guard_native_cli_observation as observation
from cargo_capacity_guard import _array, _object, _text


class EnvironmentTests(unittest.TestCase):
    def test_current_registry_role_order_and_protected_hardlink_aliases_are_preserved(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            fixture = Fixture(Path(directory))
            alias = fixture.root / "tmp/aaa-protected-alias.bin"
            os.link(fixture.protected, alias)
            row = {**fixture.protected_row, "path": str(alias)}
            refs = [fixture.protected_row, row]
            fixture.write_json(fixture.registry, {"schema": "krr-protected-refs-successor-v1",
                                                  "physicalRefCount": 2, "refs": refs})
            cap = _object(fixture.request["capacityAdmission"], "capacity")
            cap["refs"] = refs
            cap["protectedRegistry"] = observation.file_record(fixture.registry)
            value = json.dumps([str(fixture.protected), str(alias)])
            fixture.environment["CARGO_CAPACITY_PROTECTED_REFS"] = value
            cap["environmentValue"] = value
            cap["environmentSha256"] = hashlib.sha256(value.encode()).hexdigest()
            fixture.save_environment_proof()
            admission = fixture.admission()
            self.assertEqual(admission.protected, [str(fixture.protected), str(alias)])
            self.assertEqual(alias.stat().st_ino, fixture.protected.stat().st_ino)

    def test_existing_just_exports_are_admitted_only_when_empty(self) -> None:
        for key in observation.EMPTY_JUST_ENVIRONMENT_KEYS:
            with self.subTest(key=key), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                fixture.admission()
                fixture.full_environment[key] = "selected"
                with self.assertRaisesRegex(RuntimeError, "selectors must be empty"):
                    fixture.admission()
                self.assertFalse((fixture.attempt / "child.json").exists())

    def test_just_cargo_and_concurrency_exports_reject_drift(self) -> None:
        for key, value in (("CARGO", "cargo"), ("CARGO_BUILD_JOBS", "3"), ("TEST_THREADS", "0")):
            with self.subTest(key=key), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                fixture.admission()
                fixture.environment[key] = value
                fixture.save_environment_proof()
                with self.assertRaisesRegex(RuntimeError, "Just (Cargo|concurrency) export"):
                    fixture.admission()
                self.assertFalse((fixture.attempt / "child.json").exists())

    def test_explicit_rustup_toolchain_remains_bound_to_request_environment(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            fixture = Fixture(Path(directory))
            fixture.environment["RUSTUP_TOOLCHAIN"] = "1.99.1"
            fixture.save_environment_proof()
            self.assertEqual(fixture.admission().environment["RUSTUP_TOOLCHAIN"], "1.99.1")
            fixture.full_environment["RUSTUP_TOOLCHAIN"] = "stable"
            with self.assertRaisesRegex(RuntimeError, "Cargo environment differs"):
                fixture.admission()
            self.assertFalse((fixture.attempt / "child.json").exists())


    def test_just_shell_overlay_values_remain_exactly_bound(self) -> None:
        for key, value in (("PWD", "/wrong"), ("SHLVL", "1"), ("_", "/arbitrary/python3"),
                           ("__CF_USER_TEXT_ENCODING", "0x0:0x0:0x0")):
            with self.subTest(key=key), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                fixture.full_environment[key] = value
                with self.assertRaises(RuntimeError):
                    fixture.admission()
                self.assertFalse((fixture.attempt / "child.json").exists())

    def test_duplicate_json_utf8_size_bool_symlink_and_role_alias(self) -> None:
        for variation in ("duplicate", "utf8", "size-bool", "symlink", "alias", "stale-output"):
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                if variation == "duplicate":
                    fixture.request_path.write_bytes(b'{"schema":"x","schema":"y"}')
                elif variation == "utf8":
                    fixture.request_path.write_bytes(b"\xff")
                elif variation == "size-bool":
                    _object(fixture.request["cargo"], "cargo")["size"] = True
                    fixture.save_request()
                elif variation == "symlink":
                    alias = fixture.attempt / "alias.json"
                    alias.symlink_to(fixture.request_path)
                    fixture.full_environment[observation.REQUEST_ENV] = str(alias)
                elif variation == "alias":
                    fixture.request["metadataObservation"] = fixture.request["metadata"]
                    fixture.save_request()
                else:
                    (fixture.attempt / "observation.json").write_text("stale")
                if variation in ("duplicate", "utf8"):
                    fixture.full_environment[observation.REQUEST_SHA_ENV] = hashlib.sha256(fixture.request_path.read_bytes()).hexdigest()
                with self.assertRaises((RuntimeError, OSError)):
                    fixture.admission()

    def test_metadata_package_target_and_probe_negative_variants(self) -> None:
        for variation in ("name", "id", "manifest", "duplicate", "target-name", "kind", "source", "nonce", "exit", "environment"):
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                pin = _object(fixture.request["metadata"], "metadata")
                path = Path(_text(pin["path"], "metadata path"))
                metadata = observation.parse_json(path.read_bytes())
                package = _object(_array(metadata["packages"], "packages")[0], "package")
                target = _object(_array(package["targets"], "targets")[0], "target")
                probe_path = Path(_text(_object(fixture.request["metadataObservation"], "probe")["path"], "probe path"))
                probe = observation.parse_json(probe_path.read_bytes())
                if variation in ("name", "id", "manifest"):
                    package[{"manifest": "manifest_path"}.get(variation, variation)] = "wrong"
                elif variation == "duplicate":
                    _array(metadata["packages"], "packages").append(dict(package))
                elif variation == "target-name":
                    target["name"] = "other"
                elif variation == "kind":
                    target["kind"] = ["lib"]
                elif variation == "source":
                    target["src_path"] = "/other"
                else:
                    probe[{"nonce": "attemptToken", "exit": "actualExit", "environment": "environment"}[variation]] = {
                        "nonce": "b" * 64, "exit": 1, "environment": {"PATH": "wrong"}}[variation]
                fixture.write_json(path, metadata)
                fixture.request["metadata"] = observation.file_record(path)
                probe["stdout"] = fixture.request["metadata"]
                fixture.write_json(probe_path, probe)
                fixture.request["metadataObservation"] = observation.file_record(probe_path)
                fixture.save_request()
                with self.assertRaises(RuntimeError):
                    fixture.admission()
