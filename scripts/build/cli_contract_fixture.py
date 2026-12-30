from __future__ import annotations
import hashlib
import json
import os
import shutil
import subprocess
import time
from pathlib import Path
from unittest.mock import patch
from cli_contract_environment import ROOT, ToolEnvironment
import cargo_capacity_guard_native_cli_observation as observation
from native_cli_control_pins import CONTROL_MANIFEST_NAME, SHARED_PINS, guard_code_paths, parse_control_manifest
from cargo_capacity_guard import JsonObject, _array, _object, _text, inspect


class Fixture(ToolEnvironment):
    def __init__(self, directory: Path, action: str = "") -> None:
        super().__init__(directory, action)
        rustc, rustup = self.rustc, self.rustup
        cargo_launcher, rustc_launcher = self.cargo_launcher, self.rustc_launcher
        self.root.joinpath(".gitignore").write_text("tmp/\ntarget/\nnode_modules/\n")
        source_paths = ("Cargo.toml", "Cargo.lock", "crates/katana-mermaid-score-cli/Cargo.toml", "Justfile", "crates/katana-mermaid-score-cli/src/main.rs")
        for name in source_paths:
            destination = self.root / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_text(name)
        self.root.joinpath("crates/katana-mermaid-score-cli/Cargo.toml").write_text(
            '[package]\nname = "katana-mermaid-score-cli"\nversion = "0.4.24"\n')
        control = parse_control_manifest(observation.parse_json((ROOT / CONTROL_MANIFEST_NAME).read_bytes()))
        for name in (*control, SHARED_PINS, "scripts/build/run_capacity_guard.py"):
            if name == "Justfile":
                continue
            destination = self.root / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        subprocess.run(["git", "init", "--quiet", str(self.root)], check=True, capture_output=True)
        rows = sorted((observation.file_record(path) for path in self.root.rglob("*")
                       if path.is_file() and not path.is_relative_to(self.root / ".git")
                       and not path.is_relative_to(self.root / "tmp") and not path.is_relative_to(self.target)
                       and not path.is_relative_to(self.root / "node_modules")),
                      key=lambda row: _text(row["path"], "path").encode())
        self.source = self.attempt / "source.json"
        self.write_json(self.source, {"schema": "krr-native-build-source-manifest-v1",
                                     "files": rows, "digest": observation.source_digest(rows)})
        self.state = self.root / "tmp/.cargo-capacity-guard-v2.json"
        self.write_json(self.state, {key: value for key, value in observation.policy(self.target).items()
                                     if key != "threshold_bytes"})
        metadata = self.attempt / "metadata.json"
        self.write_json(metadata, {"version": 1, "workspace_root": str(self.root), "target_directory": str(self.target),
            "packages": [{"id": "cli-id", "name": "katana-mermaid-score-cli", "features": {},
                          "manifest_path": str(self.root / "crates/katana-mermaid-score-cli/Cargo.toml"),
                          "targets": [{"name": "mermaid-score", "kind": ["bin"],
                                       "src_path": str(self.root / "crates/katana-mermaid-score-cli/src/main.rs")}]}]})
        stderr = self.attempt / "metadata.stderr.raw"
        stderr.write_bytes(b"")
        probe = self.attempt / "metadata-observation.json"
        self.write_json(probe, {"argv": [str(self.rtk), "proxy", str(cargo_launcher), "metadata", "--frozen",
                                       "--format-version", "1", "--no-deps", "--manifest-path", str(self.root / "Cargo.toml")],
            "stdout": observation.file_record(metadata), "stderr": observation.file_record(stderr),
            "label": "probe-1-cargo-metadata", "cwd": str(self.root), "attemptToken": self.nonce,
            "environment": self.environment, "environmentSha256": observation.environment_digest(self.environment),
            "pid": os.getpid(), "actualExit": 0, "startedNs": "1", "endedNs": "2", "reaped": True, "errors": []})
        pin = observation.file_record(self.protected)
        value = self.protected.stat()
        self.protected_row = {**pin, "dev": value.st_dev, "ino": value.st_ino, "mode": value.st_mode}
        self.registry = self.root / "tmp/registry.json"
        self.write_json(self.registry, {"schema": "krr-protected-refs-successor-v1", "physicalRefCount": 1,
                                       "refs": [self.protected_row]})
        issued = time.monotonic_ns()
        self.request: JsonObject = {
            "schema": observation.REQUEST_SCHEMA, "attemptToken": self.nonce, "cwd": str(self.root),
            "target": str(self.target), "binaryPath": str(self.binary),
            "issuedMonotonicNs": str(issued), "expiresMonotonicNs": str(issued + observation.REQUEST_TTL_NS),
            "cargo": observation.file_record(self.cargo), "rustc": observation.file_record(rustc),
            "cargoLauncher": {"path": str(cargo_launcher), "resolvedPath": str(rustup),
                              "sha256": observation.file_record(rustup)["sha256"],
                              "resolutionArgv": [str(rustup), "which", "cargo"]},
            "rustcLauncher": {"path": str(rustc_launcher), "resolvedPath": str(rustup),
                              "sha256": observation.file_record(rustup)["sha256"],
                              "resolutionArgv": [str(rustup), "which", "rustc"]},
            "sourceManifest": observation.file_record(self.source),
            "sourceDigest": observation.source_digest(rows), "metadata": observation.file_record(metadata),
            "metadataObservation": observation.file_record(probe),
            "expectedPackage": {"id": "cli-id", "name": "katana-mermaid-score-cli",
                                "manifestPath": str(self.root / "crates/katana-mermaid-score-cli/Cargo.toml")},
            "expectedTarget": {"name": "mermaid-score", "kind": ["bin"],
                               "srcPath": str(self.root / "crates/katana-mermaid-score-cli/src/main.rs")},
            "environment": self.environment, "environmentSha256": observation.environment_digest(self.environment),
            "guardCodePins": [observation.file_record(path) for path in guard_code_paths(self.root)],
            "capacityAdmission": {"state": observation.file_record(self.state),
                "protectedRegistry": observation.file_record(self.registry), "refs": [self.protected_row],
                "capacityPolicy": observation.policy(self.target),
                "environmentValue": self.environment["CARGO_CAPACITY_PROTECTED_REFS"],
                "environmentSha256": hashlib.sha256(self.environment["CARGO_CAPACITY_PROTECTED_REFS"].encode()).hexdigest()},
        }
        self.save_request()

    @staticmethod
    def write_json(path: Path, value: object) -> None:
        path.write_text(json.dumps(value))

    def save_request(self) -> None:
        self.write_json(self.request_path, self.request)
        self.full_environment = {**self.environment, observation.REQUEST_ENV: str(self.request_path),
                                 observation.REQUEST_SHA_ENV: hashlib.sha256(self.request_path.read_bytes()).hexdigest()}

    def isolate_rtk(self) -> Path:
        source = shutil.which("rtk", path=self.environment["PATH"])
        if source is None:
            raise AssertionError("RTK fixture provenance unavailable")
        source_path = Path(source).resolve(strict=True)
        isolated = self.tools / "rtk"
        isolated.unlink()
        shutil.copyfile(source_path, isolated)
        isolated.chmod(0o700)
        if isolated.read_bytes() != source_path.read_bytes():
            raise AssertionError("isolated RTK copy differs")
        self.command = [str(isolated), "proxy", "cargo", *observation.BUILD_FLAGS]
        self.environment["CARGO"] = " ".join(observation.cargo_proxy_command(self.environment))
        probe_path = Path(_text(_object(self.request["metadataObservation"], "metadata probe")["path"],
                                "metadata probe path"))
        probe = observation.parse_json(probe_path.read_bytes())
        argv = _array(probe["argv"], "metadata argv")
        argv[0] = str(isolated)
        self.write_json(probe_path, probe)
        self.request["metadataObservation"] = observation.file_record(probe_path)
        self.save_environment_proof()
        return isolated

    def save_environment_proof(self) -> None:
        self.request["environmentSha256"] = observation.environment_digest(self.environment)
        probe_path = Path(_text(_object(self.request["metadataObservation"], "probe")["path"], "probe path"))
        probe = observation.parse_json(probe_path.read_bytes())
        probe["environment"] = self.environment
        probe["environmentSha256"] = self.request["environmentSha256"]
        self.write_json(probe_path, probe)
        self.request["metadataObservation"] = observation.file_record(probe_path)
        self.save_request()

    def admission(self) -> observation.Admission:
        with patch.dict(os.environ, self.full_environment, clear=True):
            return observation.validate_request(self.root, self.command, os.environ)

    def run(self) -> tuple[int, JsonObject]:
        with patch.dict(os.environ, self.full_environment, clear=True):
            admission = observation.validate_request(self.root, self.command, os.environ)
            report = inspect(self.root, self.target, self.state, 2, admission.state_sha256)
            code = observation.observe(admission, self.command, self.root, report,
                                       lambda: inspect(self.root, self.target, self.state, 2, admission.state_sha256))
        return code, observation.parse_json((self.attempt / "observation.json").read_bytes())

    def events(self) -> list[JsonObject]:
        return [{"reason": "compiler-artifact", "package_id": "cli-id", "target": {"name": "mermaid-score", "kind": ["bin"],
                 "src_path": str(self.root / "crates/katana-mermaid-score-cli/src/main.rs")},
                 "executable": str(self.binary), "filenames": [str(self.binary)], "fresh": False,
                 "features": [], "profile": {"opt_level": "0", "debuginfo": 2, "debug_assertions": True,
                                               "overflow_checks": True, "test": False}},
                {"reason": "build-finished", "success": True}]
