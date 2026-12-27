import path from "node:path";
import type { JsonInput, JsonObject } from "./raster-json-input";

export function uniqueOwnBrowserPid(response: JsonInput): number {
  const root = object(response);
  if (!Array.isArray(root.processInfo))
    throw new Error("Own browser CDP process inventory is missing");
  const rows = root.processInfo.map(object).filter((row) => row.type === "browser");
  if (rows.length !== 1) throw new Error("Own browser CDP must identify exactly one browser PID");
  return pid(rows[0]?.id);
}

export function parseOwnedBrowserMeasurement(
  value: JsonInput,
  expectedBrowserPid: number,
  expectedProducerPid: number,
) {
  const root = object(value),
    browser = object(root.browser),
    producer = object(root.producer),
    collector = object(root.collector);
  if (
    root.schema !== "katana-macos-owned-browser-process-v1" ||
    root.platform !== "darwin" ||
    root.beforeEndEqual !== true ||
    pid(collector.parentPid) !== expectedProducerPid ||
    !text(collector.startIdentity) ||
    pid(browser.pid) !== expectedBrowserPid ||
    pid(producer.pid) !== expectedProducerPid ||
    expectedBrowserPid === expectedProducerPid
  ) {
    throw new Error("Actual owned browser process measurement differs");
  }
  const startIdentity = text(browser.startIdentity),
    producerStartIdentity = text(producer.startIdentity);
  const osExecutablePath = absolute(browser.executablePath);
  if (!Array.isArray(browser.argv) || browser.argv.length === 0)
    throw new Error("Actual browser argv is missing");
  const argv = browser.argv.map(text);
  absolute(argv[0]);
  if (
    !Array.isArray(root.parentChain) ||
    root.parentChain.length === 0 ||
    root.parentChain.length > 64
  )
    throw new Error("Actual browser ancestry is missing");
  const parents = root.parentChain.map((value: JsonInput) => {
    const row = object(value);
    return {
      pid: pid(row.pid),
      parentPid: pid(row.parentPid),
      startIdentity: text(row.startIdentity),
    };
  });
  if (
    new Set(parents.map((row) => row.pid)).size !== parents.length ||
    parents.some((row) => row.pid === expectedBrowserPid) ||
    pid(browser.parentPid) !== parents[0]?.pid ||
    parents.some(
      (row, index) => index < parents.length - 1 && row.parentPid !== parents[index + 1]?.pid,
    ) ||
    parents.at(-1)?.pid !== expectedProducerPid ||
    parents.at(-1)?.startIdentity !== producerStartIdentity
  ) {
    throw new Error("Actual browser parent chain does not reach the producer");
  }
  return {
    collectorPid: pid(collector.pid),
    pid: expectedBrowserPid,
    startIdentity,
    producerPid: expectedProducerPid,
    producerStartIdentity,
    osExecutablePath,
    argv,
    parentChain: parents.map(({ pid, startIdentity }) => ({ pid, startIdentity })),
  };
}

function object(value: JsonInput): JsonObject {
  if (value === null || typeof value !== "object" || Array.isArray(value))
    throw new Error("Invalid browser observation record");
  return value as JsonObject;
}

function pid(value: JsonInput): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value <= 0)
    throw new Error("Invalid observed PID");
  return value;
}

function text(value: JsonInput): string {
  if (typeof value !== "string" || value === "") throw new Error("Missing observed browser value");
  return value;
}

function absolute(value: JsonInput): string {
  const result = text(value);
  if (!path.isAbsolute(result) || path.resolve(result) !== result)
    throw new Error("Actual browser path must be absolute");
  return result;
}
