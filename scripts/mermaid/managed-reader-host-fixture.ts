import fs from "node:fs";
import path from "node:path";
import { rustFactsHostReceiptSchema } from "katana-render-validation/native-build/rust-facts-host";
import { currentRustFactsHostInputs } from "../../node_modules/katana-render-validation/scripts/native-build/rust-facts-host-inputs";
import { createRustFactsHostAttemptDirectory, hostBuildOutputRecord, hostEnvironmentDigest, hostFileRecord, publishRustFactsHostBinary } from "../../node_modules/katana-render-validation/scripts/native-build/rust-facts-host-protocol";
import { mermaidRustFactsHostProfile } from "./owner-profile";
import { type ReaderInputs } from "./native-cli-managed-build-input-test-fixture";

export function createHost(inputs: ReaderInputs) {
  const { root, token, save, tool, environment, snapshot, owned } = inputs;
  const hostPrebuildEvidence = owned(
    "build",
    "host-prebuild",
    [
      tool("rtk").path,
      "proxy",
      snapshot.toolLaunchers.just?.path ?? tool("just").path,
      "rust-facts-host-prebuild",
    ],
    100,
    "rust-facts-host-prebuild",
    "",
    environment,
    { startedNs: "25", endedNs: "29" },
  );
  const hostMetadata = {
    target_directory: path.join(root, "target"),
    packages: [
      {
        id: "mermaid-host",
        name: mermaidRustFactsHostProfile.packageName,
        manifest_path: path.join(root, mermaidRustFactsHostProfile.manifestPath),
      },
      {
        id: "dependency",
        name: "host-dependency",
        manifest_path: path.join(root, "dependency/Cargo.toml"),
      },
    ],
    resolve: {
      nodes: [
        { id: "mermaid-host", dependencies: ["dependency"] },
        { id: "dependency", dependencies: [] },
      ],
    },
  };
  const hostTool = (name: string) => {
    const record = tool(name);
    return { launcher: record, executable: record };
  };
  const hostTools = {
    just: hostTool("just"),
    cargo: hostTool("cargo"),
    rustc: hostTool("rustc"),
    rtk: hostTool("rtk"),
    python3: hostTool("python3"),
    bun: hostTool("bun"),
  };
  const hostInputs = currentRustFactsHostInputs(
    root,
    hostMetadata,
    mermaidRustFactsHostProfile,
    hostTools,
    environment,
  );
  const hostReceiptPath = path.join(root, "tmp/quality/rust-facts-host/current/receipt.json");
  const hostAttempt = "00000000-0000-4000-8000-000000000002";
  createRustFactsHostAttemptDirectory(root, hostReceiptPath, hostAttempt);
  const hostBinarySource = save(
    "target/debug/mathjax_consumer_facts",
    "unexecuted Rust facts host unit binary data",
  );
  const hostBuildOutput = hostBuildOutputRecord(hostBinarySource.path);
  const hostBinary = publishRustFactsHostBinary(
    root,
    hostReceiptPath,
    hostAttempt,
    hostBuildOutput,
  );
  const hostProof = (label: string, suffix: string) => {
    const stdout = save(
      `tmp/${token}/rust-facts-host/${suffix}.stdout`,
      JSON.stringify(hostMetadata),
    );
    const stderr = save(`tmp/${token}/rust-facts-host/${suffix}.stderr`, "");
    const proof = {
      argv: [hostTools.just.executable.path, label, root],
      cwd: root,
      exitCode: 0,
      signal: null,
      error: null,
      stdout,
      stderr,
    };
    save(`tmp/${token}/rust-facts-host/${suffix}.process.json`, JSON.stringify(proof));
    return proof;
  };
  const hostValue = rustFactsHostReceiptSchema.parse({
    schema: "krr-rust-facts-host/v2",
    status: "prepared",
    root,
    attempt: hostAttempt,
    inputs: { ...hostInputs, environmentSha256: hostEnvironmentDigest(root, environment) },
    buildOutput: hostBuildOutput,
    binary: hostBinary,
    metadataBefore: hostProof("rust-facts-host-metadata", "metadata-before"),
    build: hostProof("rust-facts-host-build", "build"),
    metadataAfter: hostProof("rust-facts-host-metadata", "metadata-after"),
  });
  fs.mkdirSync(path.dirname(hostReceiptPath), { recursive: true });
  fs.writeFileSync(hostReceiptPath, JSON.stringify(hostValue));
  const hostReceipt = hostFileRecord(hostReceiptPath);
  const hostPrebuild = {
    ...hostPrebuildEvidence,
    receipt: hostReceipt,
  };
  return { hostReceiptPath, hostPrebuild };
}
