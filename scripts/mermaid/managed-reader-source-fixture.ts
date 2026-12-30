import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { sha256 } from "./mermaid-pair-manifest";
import { digestFileRecords } from "./native-build-receipt";
import { writeFile } from "./native-classic-capture-test-fixture";
import { managedControlNames } from "./native-cli-managed-inputs";
import { mermaidRustFactsHostProfile } from "./owner-profile";

function pythonHostSources(directory: string): string[] {
  const files: string[] = [];
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) files.push(...pythonHostSources(file));
    else if (entry.isFile() && file.endsWith(".py")) files.push(file);
  }
  return files;
}

export function createSources() {
  // 全reader入口の単体data graph。Cargo/native/コピーしたTSを実行しない。
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "managed-reader-unit-")));
  const token = "f".repeat(64);
  const save = (name: string, bytes: string) => {
    const file = path.join(root, name);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    return writeFile(file, bytes);
  };
  const json = (name: string, value: unknown) => save(name, JSON.stringify(value));
  const literalSource = fs.readFileSync(
    path.join(process.cwd(), "scripts/mermaid/native-cli-managed-inputs.ts"),
    "utf8",
  );
  const control = managedControlNames.map((name) =>
    save(name, fs.readFileSync(path.join(process.cwd(), name), "utf8")),
  );
  save(
    "scripts/mermaid/native-cli-managed-shared-inputs.json",
    fs.readFileSync(path.join(process.cwd(), "scripts/mermaid/native-cli-managed-shared-inputs.json"), "utf8"),
  );
  save(".gitignore", "tmp/\ntarget/\n");
  save("Cargo.lock", "version = 4\n");
  save("Cargo.toml", '[package]\nname="katana-render-mermaid"\n');
  const copyHostSourceTree = (directory: string) => {
    const source = path.join(process.cwd(), directory);
    for (const file of pythonHostSources(source)) {
      const relative = path.relative(process.cwd(), file);
      if (fs.existsSync(path.join(root, relative))) continue;
      save(relative, `unit Rust facts host input: ${relative}\n`);
    }
  };
  for (const directory of mermaidRustFactsHostProfile.pythonSourceDirectories) {
    copyHostSourceTree(directory);
  }
  for (const name of [
    ...mermaidRustFactsHostProfile.authorityFiles,
    mermaidRustFactsHostProfile.manifestPath,
    "dependency/Cargo.toml",
    "dependency/src/lib.rs",
  ]) {
    if (!fs.existsSync(path.join(root, name))) save(name, `unit Rust facts host input: ${name}\n`);
  }
  const manifest = save("crates/katana-mermaid-score-cli/Cargo.toml", '[package]\nname="katana-mermaid-score-cli"\n');
  save("src/bin/mermaid.rs", "fn main() {}\n");
  const main = save("crates/katana-mermaid-score-cli/src/main.rs", 'include!("../../../src/bin/mermaid.rs");\n');
  const runtime = save("runtime.js", "unit runtime data");
  execFileSync("git", ["init", "--quiet", "--template="], { cwd: root });
  execFileSync("git", ["add", "."], { cwd: root });
  const names = execFileSync("git", ["ls-files", "-z"], { cwd: root })
    .toString()
    .split("\0")
    .filter(Boolean);
  const files = names
    .map((name) => {
      const raw = fs.readFileSync(path.join(root, name));
      return { path: path.join(root, name), sha256: sha256(raw), size: raw.length };
    })
    .sort((a, b) => Buffer.compare(Buffer.from(a.path), Buffer.from(b.path)));
  const source = {
    schema: "krr-native-build-source-manifest-v1",
    digest: digestFileRecords(files),
    files,
  };
  const sourcePin = json(`tmp/${token}/source-manifest.json`, source);
  const expectedSource = json("tmp/expected-source.json", source);
  return { root, token, save, json, literalSource, control, manifest, main, runtime, files, source, sourcePin, expectedSource };
}
