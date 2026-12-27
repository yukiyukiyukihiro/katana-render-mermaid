import { readFileSync, realpathSync } from "node:fs";
import { basename, resolve } from "node:path";
import { sharedDomBundleFragments } from "katana-diagram-bridge-scripts/bundle/shared-dom-fragments";

const root = realpathSync(resolve(import.meta.dir, "../.."));

export function readSharedDomScript(name: string): string {
  // 製品と同じ宣言順で、分割前のひとまとまりを隔離した実行環境へ渡す。
  const group = sharedDomBundleFragments(root).find((item) => basename(item.sourcePath) === name);
  if (!group) throw new Error(`Unknown shared DOM script: ${name}`);
  return [group, ...(group.parts ?? [])]
    .map(({ sourcePath }) => readFileSync(resolve(root, sourcePath), "utf8"))
    .join("\n");
}
