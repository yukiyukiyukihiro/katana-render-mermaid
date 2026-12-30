import path from "node:path";
import { managedRequestSchema } from "./native-cli-managed-build-schema";
import { type ReaderInputs } from "./native-cli-managed-build-input-test-fixture";

export function createRequest(inputs: ReaderInputs) {
  const { root, token, save, json, source, sourcePin, tool, policy, capacity, environment, snapshot, owned, manifest, main, control } = inputs;
  const expectedPackage = {
    id: "unit#cli",
    name: "katana-mermaid-score-cli",
    manifestPath: manifest.path,
  };
  const expectedTarget = { name: "mermaid-score", kind: ["bin"], srcPath: main.path };
  const metadataData = {
    version: 1,
    workspace_root: root,
    target_directory: policy.target,
    packages: [
      {
        id: expectedPackage.id,
        name: expectedPackage.name,
        manifest_path: manifest.path,
        features: {},
        targets: [{ name: "mermaid-score", kind: ["bin"], src_path: main.path }],
      },
    ],
  };
  const metadata = owned(
    "metadata",
    "metadata",
    [
      tool("rtk").path,
      "proxy",
      snapshot.toolLaunchers.cargo.path,
      "metadata",
      "--frozen",
      "--format-version",
      "1",
      "--no-deps",
      "--manifest-path",
      path.join(root, "Cargo.toml"),
    ],
    101,
    "probe-5-cargo-metadata",
    JSON.stringify(metadataData),
  );
  const metadataPin = json(`tmp/${token}/metadata.json`, metadataData);
  const metadataObservation = json(`tmp/${token}/metadata-observation.json`, {
    ...metadata.observation,
    stdout: metadataPin,
    stderr: save(`tmp/${token}/metadata.stderr.raw`, ""),
  });
  const guardCodePins = [
    "node_modules/katana-render-validation/scripts/build/cargo_capacity_guard.py",
    "node_modules/katana-render-validation/scripts/build/cargo_capacity_guard_lock.py",
    "scripts/build/cargo_capacity_guard_native_cli_observation.py",
  ].map((name) => {
    const pin = control.find((pin) => pin.path === path.join(root, name));
    if (pin === undefined) throw new Error("unit guard code missing");
    return pin;
  });
  const request = managedRequestSchema.parse({
    schema: "krr-native-cli-guard-request-v2",
    attemptToken: token,
    cwd: root,
    target: policy.target,
    binaryPath: path.join(root, "target/debug/mermaid-score"),
    issuedMonotonicNs: "1",
    expiresMonotonicNs: "120000000001",
    cargo: tool("cargo"),
    rustc: tool("rustc"),
    cargoLauncher: snapshot.toolLaunchers.cargo,
    rustcLauncher: snapshot.toolLaunchers.rustc,
    sourceManifest: sourcePin,
    sourceDigest: source.digest,
    metadata: metadataPin,
    metadataObservation,
    expectedPackage,
    expectedTarget,
    environment,
    environmentSha256: snapshot.environmentSha256,
    guardCodePins,
    capacityAdmission: capacity,
  });
  const requestPin = json(`tmp/${token}/request.json`, request);
  return { expectedPackage, expectedTarget, metadata, metadataPin, metadataObservation, guardCodePins, request, requestPin };
}
