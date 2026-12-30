import fs from "node:fs";
import path from "node:path";
import { sha256 } from "./mermaid-pair-manifest";
import { digestStringRecord } from "./native-build-receipt";
import { writeFile } from "./native-classic-capture-test-fixture";
import { type createSources } from "./managed-reader-source-fixture";

function toolPin(file: string) {
  const canonicalPath = fs.realpathSync(file);
  const raw = fs.readFileSync(canonicalPath);
  return { path: canonicalPath, sha256: sha256(raw), size: raw.length };
}

let runningBunPin: ReturnType<typeof toolPin> | undefined;

function inventory(source: string, name: string): string[] {
  const block = source.match(new RegExp(`const ${name} = \\[([\\s\\S]*?)\\];`));
  if (block?.[1] === undefined) throw new Error("Managed reader fixture inventory is absent");
  return [...block[1].matchAll(/"([^"\n]+)"/g)].map((match) => match[1] ?? "");
}

function createJustDispatcher(root: string, enabled: boolean, nativeJustPath: string) {
  if (!enabled) return undefined;
  fs.chmodSync(nativeJustPath, 0o700);
  const dispatcherPath = path.join(root, "tmp/toolchain/bin/just-dispatcher.py");
  fs.mkdirSync(path.dirname(dispatcherPath), { recursive: true });
  const dispatcher = writeFile(dispatcherPath, "unit Just dispatcher");
  fs.chmodSync(dispatcher.path, 0o700);
  const aliasPath = path.join(path.dirname(dispatcher.path), "just");
  fs.symlinkSync(dispatcher.path, aliasPath);
  return {
    path: aliasPath,
    resolvedPath: dispatcher.path,
    sha256: sha256(fs.readFileSync(dispatcher.path)),
    resolutionArgv: [aliasPath, "--evaluate", "NATIVE_JUST_EXECUTABLE"],
  };
}

export function createTools(src: ReturnType<typeof createSources>, withJustDispatcher: boolean) {
  const { root, save, json, literalSource, control, files } = src;
  const tools = Object.fromEntries(
    ["cargo", "rustc", "rtk", "just", "git", "bash"].map((name) => [
      name,
      save(`tmp/toolchain/${name}`, `unexecuted unit ${name} data`),
    ]),
  );
  const nativeJust = tools.just;
  if (nativeJust === undefined) throw new Error("Unit native Just fixture missing");
  const python = process.env.PATH?.split(path.delimiter)
    .map((base) => path.join(base, "python3"))
    .find((file) => fs.existsSync(file) && (fs.statSync(file).mode & 0o111) !== 0);
  if (python === undefined) throw new Error("Unit PATH python3 unavailable");
  tools.python3 = toolPin(python);
  // 起動済みBunの期待値だけを共有し、検証側は毎回実ファイルを読み直す。
  runningBunPin ??= toolPin(process.execPath);
  tools.bun = { ...runningBunPin };
  tools.lsof = toolPin(process.platform === "darwin" ? "/usr/sbin/lsof" : "/usr/bin/lsof");
  const git = process.env.PATH?.split(path.delimiter)
    .map((base) => path.join(base, "git"))
    .find((file) => fs.existsSync(file) && (fs.statSync(file).mode & 0o111) !== 0);
  if (git === undefined) throw new Error("Unit actual Git unavailable");
  tools.git = toolPin(git);
  const tool = (name: string) => {
    const pin = tools[name];
    if (pin === undefined) throw new Error("unit tool missing");
    return pin;
  };
  const rustup = save("tmp/toolchain/bin/rustup", "unexecuted unit Rustup dispatcher");
  fs.chmodSync(rustup.path, 0o700);
  const launcherDirectory = path.dirname(rustup.path);
  fs.chmodSync(tool("rtk").path, 0o700);
  fs.symlinkSync(tool("rtk").path, path.join(launcherDirectory, "rtk"));
  const toolLauncher = (name: "cargo" | "rustc") => {
    const launcher = path.join(launcherDirectory, name);
    fs.symlinkSync(rustup.path, launcher);
    return {
      path: launcher,
      resolvedPath: rustup.path,
      sha256: sha256(fs.readFileSync(rustup.path)),
      resolutionArgv: [rustup.path, "which", name],
    };
  };
  const justLauncher = createJustDispatcher(root, withJustDispatcher, nativeJust.path);
  const toolLaunchers = {
    cargo: toolLauncher("cargo"),
    rustc: toolLauncher("rustc"),
    ...(justLauncher === undefined ? {} : { just: justLauncher }),
  };
  const protectedPin = save("tmp/protected", "unit protected bytes"),
    protectedStat = fs.statSync(protectedPin.path);
  const refs = [
    { ...protectedPin, dev: protectedStat.dev, ino: protectedStat.ino, mode: protectedStat.mode },
  ];
  const registry = json("tmp/approved-registry.json", {
    schema: "krr-protected-refs-successor-v1",
    physicalRefCount: refs.length,
    refs,
  });
  const policy = {
    metric: "unique-inode-allocated-bytes",
    metric_version: 1,
    baseline_bytes: 8053063680,
    factor: 2,
    threshold_bytes: 16106127360,
    target: path.join(root, "target"),
  };
  const state = json("tmp/.cargo-capacity-guard-v2.json", policy),
    protectedEnv = JSON.stringify(refs.map((pin) => pin.path));
  const capacity = {
    state,
    protectedRegistry: registry,
    refs,
    capacityPolicy: policy,
    environmentValue: protectedEnv,
    environmentSha256: sha256(Buffer.from(protectedEnv)),
  };
  const environment = {
    PATH: launcherDirectory + path.delimiter + process.env.PATH,
    HOME: path.join(root, "tmp/home"),
    PWD: root,
    _: python,
    SHLVL: "0",
    RUSTFLAGS: "-D warnings",
    RUSTUP_TOOLCHAIN: "1.99.1",
    CARGO: `${path.join(launcherDirectory, "rtk")} proxy cargo`,
    CARGO_BUILD_JOBS: "2",
    TEST_THREADS: "2",
    CARGO_CAPACITY_PROTECTED_REFS: protectedEnv,
    __CARGO_TEMPORARY_BUILD_DIR_NEW_LAYOUT_OPT_OUT: "1",
    ...Object.fromEntries(inventory(literalSource, "emptySelectors").map((name) => [name, ""])),
  };
  const bases: string[] = [];
  for (let base = root; ; base = path.dirname(base)) {
    bases.push(base);
    if (base === path.dirname(base)) break;
  }
  const chains = bases.flatMap((base) => [
    path.join(base, "rust-toolchain"),
    path.join(base, "rust-toolchain.toml"),
  ]);
  const absentConfigs = [
    ...new Set([
      ...bases.flatMap((base) => [
        path.join(base, ".cargo/config"),
        path.join(base, ".cargo/config.toml"),
      ]),
      path.join(environment.HOME, ".cargo/config"),
      path.join(environment.HOME, ".cargo/config.toml"),
    ]),
  ];
  const snapshot = {
    source: files,
    tools,
    toolLaunchers,
    control,
    environment,
    environmentSha256: digestStringRecord(environment),
    capacityAdmission: capacity,
    toolchainFiles: chains.filter((file) => fs.existsSync(file)).map(toolPin),
    toolchainAbsent: chains.filter((file) => !fs.existsSync(file)),
  };
  return { tool, registry, policy, capacity, environment, absentConfigs, snapshot };
}
