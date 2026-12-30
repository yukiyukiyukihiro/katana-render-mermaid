from __future__ import annotations
from native_producer_fixtures import ProducerFixture
import json
import os
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace
from typing import cast
from unittest.mock import patch
import native_cli_build_bindings as bindings
import cargo_capacity_guard_native_cli_observation as guard
import produce_native_cli_build_receipt as producer
from native_cli_shared import process_proof as owner

class RetentionTests(ProducerFixture):
    def test_capacity_preflight_failure_stops_before_cargo(self) -> None:
        attempt = self.root / "tmp" / ("e" * 64)
        attempt.mkdir(parents=True)
        stdout = attempt / "stdout.raw"
        stderr = attempt / "stderr.raw"
        stdout.write_text("{}\n")
        stderr.write_text("capacity unavailable\n")
        lifecycle = attempt / "lifecycle.json"
        lifecycle.write_text(json.dumps({"exitCode": 1, "groupClosed": True,
            "rawFdsClosed": True, "raw": [{"path": str(stdout)}, {"path": str(stderr)}]}))
        binding = SimpleNamespace(tools={"python3": {"path": sys.executable}}, child_environment={})
        cargo_calls: list[object] = []

        def measured(argv: list[str], **kwargs: object) -> subprocess.CompletedProcess[bytes]:
            cast(Callable[[Path], None], kwargs["lifecycle_sink"])(lifecycle)
            cargo_calls.append(argv)
            return subprocess.CompletedProcess(argv, 1, b"{}\n", b"capacity unavailable\n")

        with patch.object(owner, "_measurement_command", side_effect=measured):
            with self.assertRaisesRegex(RuntimeError, "capacity preflight did not admit"):
                producer._capacity_preflight(cast(bindings.Bindings, binding), self.root, attempt)
        self.assertEqual(len(cargo_calls), 1)
        self.assertNotIn("krr-build", cast(list[str], cargo_calls[0]))

    def test_capacity_preflight_retains_existing_debug_profile(self) -> None:
        target = self.root / "target"
        report = {**guard.policy(target), "metric_available": True, "current_bytes": 1024,
                  "over_capacity": False, "removed": [], "cleanup_status": "not-needed"}
        attempt, lifecycle, binding = self._preflight_fixture("f", report, retain_debug=True)
        debug_profile = target / "debug"
        observed: list[list[str]] = []

        def measured(argv: list[str], **kwargs: object) -> subprocess.CompletedProcess[bytes]:
            observed.append(argv)
            cast(Callable[[Path], None], kwargs["lifecycle_sink"])(lifecycle)
            return subprocess.CompletedProcess(argv, 0, (json.dumps(report) + "\n").encode(), b"")

        with patch.object(owner, "_measurement_command", side_effect=measured):
            producer._capacity_preflight(cast(bindings.Bindings, binding), self.root, attempt)
        self.assertEqual(
            observed[0][observed[0].index("--retain-profile") + 1], str(debug_profile)
        )

    def test_capacity_preflight_rejects_debug_profile_symlink(self) -> None:
        attempt = self.root / "tmp" / ("g" * 64)
        attempt.mkdir(parents=True)
        target = self.root / "target"
        target.mkdir()
        (target / "debug").symlink_to(self.root / "missing-debug", target_is_directory=True)
        binding = SimpleNamespace(
            tools={"python3": {"path": sys.executable}},
            child_environment={"PATH": os.environ["PATH"], "CARGO_CAPACITY_PROTECTED_REFS": "[]"},
        )
        with self.assertRaisesRegex(RuntimeError, "retained profile"):
            producer._capacity_preflight(cast(bindings.Bindings, binding), self.root, attempt)
