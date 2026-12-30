import { describe, expect, test } from "bun:test";
import { managedRequestSchema } from "./native-cli-managed-build-schema";
import { validateManagedCliArtifact } from "./native-cli-managed-cargo";
import { managedCapacitySchema, managedFileSchema } from "./native-cli-managed-input-schema";
import "./managed-reader-lifecycle-cases";

const pin = { path: "/unit/file", sha256: "a".repeat(64), size: 1 };
const capacity = {
  state: pin,
  protectedRegistry: pin,
  refs: [{ ...pin, dev: 1, ino: 2, mode: 33188 }],
  capacityPolicy: {
    metric: "unique-inode-allocated-bytes",
    metric_version: 1,
    baseline_bytes: 8053063680,
    factor: 2,
    threshold_bytes: 16106127360,
    target: "/unit/target",
  },
  environmentValue: '["/unit/file"]',
  environmentSha256: "b".repeat(64),
};
const rustToolLauncher = (name: string) => ({
  path: `/unit/${name}`,
  resolvedPath: "/unit/rustup",
  sha256: "c".repeat(64),
  resolutionArgv: ["/unit/rustup", "which", name],
});
const request = {
  schema: "krr-native-cli-guard-request-v2",
  attemptToken: "a".repeat(64),
  cwd: "/unit",
  target: "/unit/target",
  binaryPath: "/unit/target/debug/mermaid-score",
  issuedMonotonicNs: "1",
  expiresMonotonicNs: "120000000001",
  cargo: pin,
  rustc: pin,
  cargoLauncher: rustToolLauncher("cargo"),
  rustcLauncher: rustToolLauncher("rustc"),
  sourceManifest: pin,
  sourceDigest: "a".repeat(64),
  metadata: pin,
  metadataObservation: pin,
  expectedPackage: {
    id: "unit#cli",
    name: "katana-mermaid-score-cli",
    manifestPath: "/unit/crates/katana-mermaid-score-cli/Cargo.toml",
  },
  expectedTarget: {
    name: "mermaid-score",
    kind: ["bin"],
    srcPath: "/unit/crates/katana-mermaid-score-cli/src/main.rs",
  },
  environment: { PATH: "/unit", RUSTFLAGS: "-D warnings" },
  environmentSha256: "a".repeat(64),
  guardCodePins: [pin],
  capacityAdmission: capacity,
};
const artifact = {
  executable: "/unit/target/debug/mermaid-score",
  fresh: true,
  filenames: ["/unit/target/debug/mermaid-score"],
  features: [],
  profile: {
    opt_level: "0",
    debuginfo: 2,
    debug_assertions: true,
    overflow_checks: true,
    test: false,
  },
  target: {
    name: "mermaid-score",
    kind: ["bin"],
    src_path: "/unit/crates/katana-mermaid-score-cli/src/main.rs",
  },
};

describe("managed CLI strict unit boundaries; no actual build evidence", () => {
  test("request keeps exact launcher and nested boundaries", () => {
    expect(Object.keys(managedRequestSchema.parse(request))).toHaveLength(21);
    for (const value of [
      { ...request, extra: true },
      { ...request, cargo: { ...pin, extra: true } },
      {
        ...request,
        cargoLauncher: { ...request.cargoLauncher, resolutionArgv: ["/other", "which", "cargo"] },
      },
      { ...request, expectedTarget: { ...request.expectedTarget, kind: ["lib"] } },
      { ...request, capacityAdmission: { ...capacity, extra: true } },
    ]) {
      expect(() => managedRequestSchema.parse(value)).toThrow();
    }
  });
  test("required request bindings cannot be omitted", () => {
    for (const key of [
      "sourceManifest",
      "rustc",
      "cargoLauncher",
      "rustcLauncher",
      "guardCodePins",
      "metadataObservation",
      "capacityAdmission",
    ] as const) {
      const value: { [key: string]: unknown } = { ...request };
      delete value[key];
      expect(() => managedRequestSchema.parse(value)).toThrow();
    }
  });
  test("fixed capacity and file shape reject threshold weakening and bool sizes", () => {
    expect(() =>
      managedCapacitySchema.parse({
        ...capacity,
        capacityPolicy: { ...capacity.capacityPolicy, threshold_bytes: 16106127361 },
      }),
    ).toThrow();
    expect(() => managedFileSchema.parse({ ...pin, size: true })).toThrow();
  });
  test("fresh and rebuilt artifacts keep boolean distinction", () => {
    expect(validateManagedCliArtifact(artifact).fresh).toBe(true);
    expect(validateManagedCliArtifact({ ...artifact, fresh: false }).fresh).toBe(false);
  });
  test("missing, boolean and unauthorized selected features reject", () => {
    for (const features of [undefined, true, ["unauthorized"], ["x", "x"]]) {
      expect(() => validateManagedCliArtifact({ ...artifact, features })).toThrow();
    }
  });
  test("profile type, domain, test mode and extra fields reject", () => {
    for (const profile of [
      undefined,
      true,
      { ...artifact.profile, test: true },
      { ...artifact.profile, debuginfo: true },
      { ...artifact.profile, debuginfo: 3 },
      { ...artifact.profile, opt_level: "9" },
      { ...artifact.profile, extra: true },
    ]) {
      expect(() => validateManagedCliArtifact({ ...artifact, profile })).toThrow();
    }
  });
  test("external Cargo supported debug domains retain strict managed configuration", () => {
    for (const debuginfo of [null, 0, 1, 2, "line-directives-only", "line-tables-only"] as const) {
      expect(
        validateManagedCliArtifact({ ...artifact, profile: { ...artifact.profile, debuginfo } })
          .profile.debuginfo,
      ).toBe(debuginfo);
    }
  });
});
