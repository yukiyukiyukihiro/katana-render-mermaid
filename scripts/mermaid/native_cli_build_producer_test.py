"""CLI producerの入力境界と既存owner接続を検査する有限単体契約。"""
import json
import tomllib
import unittest
from pathlib import Path

from native_producer_lifecycle import AttemptCleanupTests
from native_producer_lifecycle import CompletionBoundaryTests
from native_producer_input import InputAdmissionTests
from native_producer_capacity import CapacityTests
from native_producer_retention import RetentionTests
from native_producer_toolchain import ToolchainTests
from native_producer_just import JustEnvironmentTests


class ScoringCliTests(unittest.TestCase):
    def test_scoring_uses_the_distributed_entry_and_fixed_backend(self) -> None:
        root = Path(__file__).resolve().parents[2]
        owner = json.loads((root / "scripts/mermaid/owner-profile.json").read_text())
        renderer = tomllib.loads((root / "Cargo.toml").read_text())
        manifest = root / owner["packageManifestPath"]
        score = tomllib.loads(manifest.read_text())
        self.assertFalse(score["package"]["publish"])
        self.assertEqual(score["package"]["version"], renderer["package"]["version"])
        self.assertEqual(score["package"]["name"], owner["packageName"])
        self.assertEqual(score.get("features", {}), {})
        dependency = score["dependencies"][renderer["package"]["name"]]
        self.assertEqual((manifest.parent / dependency["path"]).resolve(), root)
        self.assertFalse(dependency["default-features"])
        self.assertEqual(dependency["features"], ["embedded-v8"])
        self.assertEqual(renderer["features"]["default"], dependency["features"])
        public = next(b for b in renderer["bin"] if b["name"] == "mermaid")
        self.assertEqual(public["required-features"], dependency["features"])
        self.assertEqual(score["bin"][0]["name"], owner["binaryName"])
        self.assertNotEqual(owner["binaryName"], public["name"])
        entry = manifest.parent / score["bin"][0]["path"]
        self.assertEqual(entry, root / owner["targetSourcePath"])
        self.assertEqual(entry.read_text().splitlines()[-1], f'include!("../../../{public["path"]}");')


if __name__ == "__main__":
    unittest.main()
