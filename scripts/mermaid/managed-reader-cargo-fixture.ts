import fs from "node:fs";
import type { FileRecord } from "./native-build-receipt";
import { managedObservationSchema } from "./native-cli-managed-build-schema";
import { type ReaderInputs } from "./native-cli-managed-build-input-test-fixture";
import { type createRequest } from "./managed-reader-request-fixture";

function identity(pin: FileRecord) {
  const stat = fs.statSync(pin.path, { bigint: true });
  return {
    ...pin,
    device: Number(stat.dev),
    inode: Number(stat.ino),
    mtimeNs: stat.mtimeNs.toString(),
    ctimeNs: stat.ctimeNs.toString(),
  };
}
export function createCargo(inputs: ReaderInputs, req: ReturnType<typeof createRequest>) {
  const { root, token, save, json, source, sourcePin, tool, policy, capacity, environment, absentConfigs, snapshot, owned, main } = inputs;
  const { expectedPackage, expectedTarget, metadataPin, metadataObservation, guardCodePins, requestPin } = req;
  const outerEnv: { [key: string]: string } = {
    ...environment,
    KRR_NATIVE_CLI_GUARD_REQUEST: requestPin.path,
    KRR_NATIVE_CLI_GUARD_REQUEST_SHA256: requestPin.sha256,
  };
  delete outerEnv.PWD;
  delete outerEnv._;
  const build = owned(
    "build",
    "build",
    [
      tool("rtk").path,
      "proxy",
      snapshot.toolLaunchers.just?.path ?? tool("just").path,
      "mermaid-build",
    ],
    102,
    "probe-6-native-cli-build",
    "unit outer output",
    outerEnv,
  );
  const binary = identity(save("target/debug/mermaid-score", "unexecuted unit binary data"));
  const artifact = {
    reason: "compiler-artifact",
    package_id: expectedPackage.id,
    target: { name: "mermaid-score", kind: ["bin"], src_path: main.path },
    executable: binary.path,
    fresh: true,
    filenames: [binary.path],
    features: [],
    profile: {
      opt_level: "0",
      debuginfo: 2,
      debug_assertions: true,
      overflow_checks: true,
      test: false,
    },
  };
  const finished = { reason: "build-finished", success: true };
  const cargo = {
    argv: [
      tool("rtk").path,
      "proxy",
      "cargo",
      "build",
      "-p",
      "katana-mermaid-score-cli",
      "--message-format=json-render-diagnostics",
    ],
    stdout: save(
      `tmp/${token}/cargo.stdout.raw`,
      `${JSON.stringify(artifact)}\n${JSON.stringify(finished)}\n`,
    ),
    stderr: save(`tmp/${token}/cargo.stderr.raw`, ""),
    cwd: root,
    attemptToken: token,
    environment,
    environmentSha256: snapshot.environmentSha256,
    pid: 104,
    parentPid: 103,
    sessionId: 102,
    processGroupId: 102,
    spawnObservedMonotonicNs: "2",
    startedNs: "35",
    endedNs: "45",
    actualExit: 0,
    signal: null,
    reaped: true,
    rawFdsClosed: true,
    errors: [],
  };
  const rustupResolutionQueries = (["cargo", "rustc"] as const).flatMap((name, index) => [
    owned(
      "tool-query",
      `rustup-${name}`,
      [snapshot.toolLaunchers[name].resolvedPath, "which", name],
      108 + index,
      `probe-rustup-${name}`,
      `${tool(name).path}\n`,
    ),
    owned(
      "tool-query",
      `rustup-${name}-after`,
      [snapshot.toolLaunchers[name].resolvedPath, "which", name],
      110 + index,
      `probe-rustup-${name}`,
      `${tool(name).path}\n`,
      environment,
      { startedNs: "46", endedNs: "48" },
    ),
  ]);
  const justLauncher = snapshot.toolLaunchers.just;
  const justResolutionQueries =
    justLauncher === undefined
      ? undefined
      : [
          owned(
            "tool-query",
            "just-resolution-before",
            [tool("rtk").path, "proxy", ...justLauncher.resolutionArgv],
            112,
            "probe-just-resolution",
            tool("just").path,
            environment,
            { startedNs: "5", endedNs: "8" },
          ),
          owned(
            "tool-query",
            "just-resolution-after",
            [tool("rtk").path, "proxy", ...justLauncher.resolutionArgv],
            113,
            "probe-just-resolution",
            `${tool("just").path}\n`,
            environment,
            { startedNs: "60", endedNs: "63" },
          ),
        ];
  const pins = {
    source: source.files,
    cargo: tool("cargo"),
    rustc: tool("rustc"),
    cargoLauncher: snapshot.toolLaunchers.cargo,
    rustcLauncher: snapshot.toolLaunchers.rustc,
    guardCodePins,
    capacityAdmission: capacity,
    rustupSelectedRustc: tool("rustc"),
    unsupportedCargoConfigsAbsent: absentConfigs,
  };
  const measurement = {
    ...policy,
    state: capacity.state.path,
    current_bytes: 1,
    over_capacity: false,
    metric_available: true,
  };
  const report = {
    ...measurement,
    removed: [],
    cleanup_attempts: [],
    cleanup_status: "not-needed",
    actual_removed_bytes: 0,
    post_clean_bytes: null,
    remaining_over_capacity: false,
    baseline_eligible: false,
  };
  const observation = managedObservationSchema.parse({
    schema: "krr-native-cli-guard-observation-v2",
    status: "cargo-completed",
    diagnosticOnly: true,
    accepted: false,
    attemptToken: token,
    request: requestPin,
    sourceManifest: sourcePin,
    sourceDigest: source.digest,
    metadata: metadataPin,
    metadataObservation,
    expectedPackage,
    expectedTarget,
    cargo: tool("cargo"),
    rustc: tool("rustc"),
    cargoLauncher: snapshot.toolLaunchers.cargo,
    rustcLauncher: snapshot.toolLaunchers.rustc,
    rustupResolutionQueries,
    guardCodePins,
    pinsBefore: pins,
    pinsAfter: pins,
    capacityBefore: json(`tmp/${token}/capacity.before.json`, report),
    capacityAfter: json(`tmp/${token}/capacity.after.json`, measurement),
    capacityProtection: capacity,
    ownedCargo: cargo,
    binaryBefore: null,
    binaryAfter: binary,
    artifact,
    buildFinished: finished,
    errors: [],
    externalGroupClosureRequired: true,
    scope: "synthetic reader unit graph; not native execution",
  });
  const observationPin = json(`tmp/${token}/observation.json`, observation);
  return { build, binary, justResolutionQueries, observation, observationPin };
}
