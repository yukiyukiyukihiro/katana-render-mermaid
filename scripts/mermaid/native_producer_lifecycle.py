from __future__ import annotations
import secrets
import tempfile
import unittest
from pathlib import Path
from typing import cast
from unittest.mock import patch
from native_cli_build_bindings import JsonObject, guard
import produce_native_cli_build_receipt as producer

class AttemptCleanupTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve()
        self.attempt = self.root / "tmp/native-cli-managed-build" / ("a" * 64)
        self.attempt.parent.mkdir(parents=True)
        self.bound_source = self.root / "source.rs"
        self.bound_source.write_text("bound\n")
        self.target_binary = self.root / "target/debug/krr"
        self.target_binary.parent.mkdir(parents=True)
        self.target_binary.write_bytes(b"frozen elsewhere")

    def _produce_fixture(self) -> Path:
        return producer.produce(
            root=self.root,
            expected_source=self.bound_source,
            expected_sha="0" * 64,
            registry=self.bound_source,
            registry_sha="1" * 64,
            cargo=self.target_binary,
            rustc=self.target_binary,
            runtime=self.target_binary,
        )

    def _fail_after_partial(self, *args: object) -> Path:
        attempt = cast(Path, args[-2])
        (attempt / "partial.bin").write_bytes(b"partial")
        raise RuntimeError("rejected")

    def test_failed_producer_removes_only_its_attempt(self) -> None:
        with (
            patch.object(secrets, "token_hex", return_value="a" * 64),
            patch.object(
                producer,
                "_produce_attempt",
                side_effect=self._fail_after_partial,
            ),
        ):
            with self.assertRaisesRegex(RuntimeError, "rejected"):
                self._produce_fixture()
        self.assertFalse(self.attempt.exists())
        self.assertEqual(self.bound_source.read_text(), "bound\n")
        self.assertEqual(self.target_binary.read_bytes(), b"frozen elsewhere")

    def test_interrupted_producer_removes_only_its_attempt(self) -> None:
        with (
            patch.object(secrets, "token_hex", return_value="a" * 64),
            patch.object(producer, "_produce_attempt", side_effect=KeyboardInterrupt),
        ):
            with self.assertRaises(KeyboardInterrupt):
                self._produce_fixture()
        self.assertFalse(self.attempt.exists())

    def test_successful_producer_preserves_frozen_attempt(self) -> None:
        receipt = self.attempt / "receipt.json"
        with (
            patch.object(secrets, "token_hex", return_value="a" * 64),
            patch.object(producer, "_produce_attempt", return_value=receipt),
        ):
            self.assertEqual(
                self._produce_fixture(),
                receipt,
            )
        self.assertTrue(self.attempt.exists())


class CompletionBoundaryTests(unittest.TestCase):
    def test_missing_observation_fields_and_completed_self_assertion_reject(self) -> None:
        invalid: JsonObject = {"schema": guard.OBSERVATION_SCHEMA,
                                       "accepted": True, "status": "cargo-completed"}
        admission = guard.Admission({}, {}, Path("/unit"), {}, [], [],
                                             Path("/unit/state"), "0" * 64, ())
        with self.assertRaisesRegex(RuntimeError, "field set differs"):
            producer.completed_observation(invalid, {}, {}, {}, admission)

    def test_exclusive_receipt_cannot_replace_existing_artifact(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary).resolve() / "receipt.json"
            original = guard.exclusive_json(path, {"status": "failed"})
            with self.assertRaises(FileExistsError):
                guard.exclusive_json(path, {"status": "completed"})
            self.assertEqual(guard.file_record(path), original)
