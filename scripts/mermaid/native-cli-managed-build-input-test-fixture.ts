import { createSources } from "./managed-reader-source-fixture";
import { createTools } from "./managed-reader-tool-fixture";
import { createOwner } from "./managed-reader-ownership-fixture";

export function createManagedReaderInputs(withJustDispatcher = false) {
  const src = createSources();
  const tools = createTools(src, withJustDispatcher);
  const owned = createOwner(src, tools);
  return { ...src, ...tools, owned };
}

export type ReaderInputs = ReturnType<typeof createManagedReaderInputs>;

export function duplicateManagedFixtureJson(bytes: string, key: string, escaped = false): string {
  const value = JSON.parse(bytes) as { [key: string]: unknown };
  const spelling = escaped
    ? `"\\u${key.charCodeAt(0).toString(16).padStart(4, "0")}${key.slice(1)}"`
    : JSON.stringify(key);
  return `{${spelling}:${JSON.stringify(value[key])},${bytes.slice(1)}`;
}
