import { createManagedReaderInputs } from "./native-cli-managed-build-input-test-fixture";
import { managedReceiptSchema } from "./native-cli-managed-build-schema";
import { createRequest } from "./managed-reader-request-fixture";
import { createCargo } from "./managed-reader-cargo-fixture";
import { createPreflight } from "./managed-reader-preflight-fixture";
import { createHost } from "./managed-reader-host-fixture";

export function createManagedReaderFixture(
  withCapacityCleanup = false,
  withJustDispatcher = false,
) {
  const inputs = createManagedReaderInputs(withJustDispatcher);
  const { root, token, json, expectedSource, registry, snapshot, runtime } = inputs;
  const req = createRequest(inputs);
  const { request, requestPin, metadata } = req;
  const { build, binary, justResolutionQueries, observation, observationPin } = createCargo(inputs, req);
  const { capacityPreflight, toolProbes } = createPreflight(inputs, withCapacityCleanup);
  const { hostReceiptPath, hostPrebuild } = createHost(inputs);
  const receipt = managedReceiptSchema.parse({
    schema: "krr-native-cli-managed-build-v3",
    status: "completed",
    accepted: true,
    attemptToken: token,
    cwd: root,
    expectedSource,
    expectedProtectedRegistry: registry,
    request: requestPin,
    capacityPreflight,
    observation: observationPin,
    metadataLifecycle: metadata.lifecycle,
    hostPrebuild,
    buildLifecycle: build.lifecycle,
    buildObservation: build.observation,
    snapshotBefore: snapshot,
    snapshotAfter: snapshot,
    binary,
    runtimeAssetPins: [runtime],
    toolProbes,
    ...(justResolutionQueries === undefined ? {} : { justResolutionQueries }),
    scope: {
      sourceEndpointsOnly: true,
      effectiveCompilerReadsProved: false,
      registryAtomicityProved: false,
      installedDependencyClosureProved: false,
      descendantClosureProved: false,
    },
  });
  const receiptPath = json(`tmp/${token}/receipt.json`, receipt).path;
  return {
    root,
    receipt,
    request,
    hostReceiptPath,
    observation,
    receiptPath,
    binaryPath: binary.path,
    runtimePath: runtime.path,
  };
}
