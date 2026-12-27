import type { RasterEndpoint, RasterRole } from "./raster-production-binding";

export interface BrowserObservationRequest {
  role: RasterRole;
  attempt: string;
  nonce: string;
  observerPython: string;
}

export interface ObservedBrowserIdentity {
  endpoint: RasterEndpoint;
  observationPath: string;
  pid: number;
  startIdentity: string;
  producerPid: number;
  producerStartIdentity: string;
  parentChain: Array<{ pid: number; startIdentity: string }>;
  argv: string[];
}
