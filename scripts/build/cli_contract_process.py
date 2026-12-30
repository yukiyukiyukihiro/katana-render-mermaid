from __future__ import annotations
import os
import signal
import tempfile
import unittest
from pathlib import Path
from functools import partial
from unittest.mock import patch
from cli_contract_fixture import Fixture
import cargo_capacity_guard_native_cli_observation as observation
from cargo_capacity_guard import _array, _object, inspect
from cargo_capacity_guard_state import REFERENCE_THRESHOLD_BYTES


class ProcessTests(unittest.TestCase):
    def test_real_child_early_exit_timeout_interrupt_and_primary_cleanup_failures(self) -> None:
        actions = {"early": "sys.exit(7)", "timeout": "time.sleep(60)",
                   "interrupt": "os.kill(os.getppid(),signal.SIGINT); time.sleep(60)",
                   "cleanup": "signal.signal(signal.SIGTERM,signal.SIG_IGN); time.sleep(60)"}
        for variation, action in actions.items():
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory), action)
                with patch.object(observation, "BUILD_LIMIT_SECONDS", 2), patch.object(observation, "TERMINATE_LIMIT_SECONDS", 0.05):
                    code, output = fixture.run()
                self.assertEqual(code, 1)
                self.assertEqual(output["status"], "failed")
                owned = _object(output["ownedCargo"], "owned")
                self.assertIs(owned["reaped"], True)
                self.assertIs(owned["rawFdsClosed"], True)
                self.assertTrue(output["errors"])
                if variation == "early":
                    self.assertEqual(owned["actualExit"], 7)
                if variation == "cleanup":
                    self.assertEqual(owned["signal"], signal.SIGKILL)
                    self.assertGreaterEqual(len(_array(output["errors"], "errors")), 2)

    def test_raw_fd_and_observation_exclusive_failure(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            fixture = Fixture(Path(directory))
            admission = fixture.admission()
            (fixture.attempt / "cargo.stderr.raw").write_bytes(b"preexisting")
            with patch.dict(os.environ, fixture.full_environment, clear=True):
                report = inspect(fixture.root, fixture.target, fixture.state, 2, admission.state_sha256)
                code = observation.observe(admission, fixture.command, fixture.root, report, partial(dict, report))
            output = observation.parse_json((fixture.attempt / "observation.json").read_bytes())
            self.assertEqual(code, 1)
            self.assertFalse((fixture.attempt / "child.json").exists())
            self.assertIs(_object(output["ownedCargo"], "owned")["rawFdsClosed"], False)
            self.assertEqual((fixture.attempt / "cargo.stderr.raw").read_bytes(), b"preexisting")
        with tempfile.TemporaryDirectory() as directory:
            fixture = Fixture(Path(directory), "(attempt/'observation.json').write_text('occupied')")
            with self.assertRaisesRegex(RuntimeError, "observation save failed; prior errors"):
                fixture.run()
            self.assertEqual((fixture.attempt / "observation.json").read_text(), "occupied")

    def test_real_spawn_failure_and_pre_capacity_failure_keep_cargo_zero(self) -> None:
        for variation in ("metric", "capacity"):
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                fixture = Fixture(Path(directory))
                with patch.dict(os.environ, fixture.full_environment, clear=True):
                    admission = observation.validate_request(fixture.root, fixture.command, os.environ)
                    report = inspect(fixture.root, fixture.target, fixture.state, 2, admission.state_sha256)
                    if variation == "metric":
                        report["metric_available"] = False
                    elif variation == "capacity":
                        report["current_bytes"] = REFERENCE_THRESHOLD_BYTES + 1
                        report["over_capacity"] = True
                    code = observation.observe(admission, fixture.command, fixture.root, report, partial(dict, report))
                output = observation.parse_json((fixture.attempt / "observation.json").read_bytes())
                self.assertEqual(code, 1)
                self.assertIsNone(_object(output["ownedCargo"], "owned")["pid"])
                self.assertFalse((fixture.attempt / "child.json").exists())
                self.assertTrue(output["errors"])

        with self.subTest(variation="proxy-spawn"), tempfile.TemporaryDirectory() as directory:
            fixture = Fixture(Path(directory))
            proxy = fixture.isolate_rtk()
            fixture.admission()
            proxy.write_text("this is not an executable image")
            code, output = fixture.run()
            owned = _object(output["ownedCargo"], "owned")
            self.assertEqual(code, 1)
            self.assertIsNone(owned["pid"])
            self.assertIsNone(owned["actualExit"])
            self.assertFalse((fixture.attempt / "child.json").exists())
            self.assertTrue(output["errors"])

        with self.subTest(variation="cargo-exec"), tempfile.TemporaryDirectory() as directory:
            fixture = Fixture(Path(directory))
            fixture.cargo.write_text("this is not an executable image")
            fixture.request["cargo"] = observation.file_record(fixture.cargo)
            fixture.save_request()
            code, output = fixture.run()
            owned = _object(output["ownedCargo"], "owned")
            self.assertEqual(code, 1)
            self.assertIsInstance(owned["pid"], int)
            self.assertNotEqual(owned["actualExit"], 0)
            self.assertIsNone(output["artifact"])
            self.assertFalse((fixture.attempt / "child.json").exists())
            self.assertEqual(fixture.binary.read_bytes(), b"before")
            self.assertTrue(output["errors"])

    def test_post_rustc_config_and_raw_inode_replacement_fail(self) -> None:
        for variation in ("rustc", "config", "raw"):
            with self.subTest(variation=variation), tempfile.TemporaryDirectory() as directory:
                if variation == "rustc":
                    action = "pathlib.Path(os.environ['PATH'].split(os.pathsep)[0]).joinpath('rustc').write_text('changed')"
                elif variation == "config":
                    action = "p=pathlib.Path(os.environ['HOME'])/'.cargo'; p.mkdir(); (p/'config.toml').write_text('[build]')"
                else:
                    action = "p=attempt/'cargo.stdout.raw'; p.rename(attempt/'original.stdout.raw'); p.write_text('replacement')"
                fixture = Fixture(Path(directory), action)
                code, output = fixture.run()
                self.assertEqual(code, 1)
                self.assertEqual(output["status"], "failed")
                self.assertTrue(output["errors"])
