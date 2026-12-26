import { readFileSync } from "node:fs";

export function readSharedDomScript(name: string): string {
  const source = import.meta.resolve(`katana-diagram-bridge-scripts/dom/${name}`);
  return readFileSync(new URL(source), "utf8");
}
