"use strict";
const fs = require("node:fs");
const vm = require("node:vm");
const { Buffer } = require("node:buffer");

// 標準入出力は計測の応答にも使う。同期コールバック内でイベントループを待たない。
const chunk = Buffer.allocUnsafe(65536);
let rest = Buffer.alloc(0);
function receive() {
  const parts = [];
  for (;;) {
    const end = rest.indexOf(10);
    if (end !== -1) {
      parts.push(rest.subarray(0, end));
      rest = rest.subarray(end + 1);
      const line = parts.length === 1 ? parts[0] : Buffer.concat(parts);
      return JSON.parse(line.toString("utf8"));
    }
    if (rest.length) parts.push(Buffer.from(rest));
    const count = fs.readSync(0, chunk, 0, chunk.length, null);
    if (!count) throw new Error("Host disconnected");
    rest = chunk.subarray(0, count);
  }
}

function send(frame) {
  writeLine(JSON.stringify(frame));
}

function writeLine(line) {
  const bytes = Buffer.from(line + "\n");
  for (let offset = 0; offset < bytes.length;) {
    offset += fs.writeSync(1, bytes, offset, bytes.length - offset);
  }
}

function contextFor(names) {
  // DOMが繰り返し参照するグローバル変数をNodeのプロキシ越しに解決しない。
  if (!vm.constants?.DONT_CONTEXTIFY) {
    throw new Error("Node.js does not support DONT_CONTEXTIFY");
  }
  const context = vm.createContext(vm.constants.DONT_CONTEXTIFY);
  // 同一の描画内に限り、同じ文字列や図形の再計測でプロセスを往復しない。
  const memo = new Map();
  let budget = 1024 * 1024;
  for (const name of names) {
    context[name] = (...args) => {
      const key = JSON.stringify({ call: name, args });
      const cached = memo.get(key);
      if (cached !== undefined) return JSON.parse(cached).value;
      writeLine(key);
      const answer = receive();
      if ("error" in answer) throw new Error(answer.error);
      if (budget > key.length) {
        const serialized = JSON.stringify(answer);
        if (key.length + serialized.length <= budget) {
          memo.set(key, serialized);
          budget -= key.length + serialized.length;
        }
      }
      return answer.value;
    };
  }
  return context;
}

function compile(sources) {
  return sources.map(([filename, source]) => new vm.Script(source, { filename }));
}

async function main() {
  send({ version: process.version, executable: process.execPath });
  const { scripts, names } = receive();
  const core = compile(scripts);
  let zenuml;
  send({ ready: true });
  for (;;) {
    const { request, plugins } = receive();
    try {
      // 同じコンパイル結果を使い、DOMとテーマは描画ごとに作り直す。
      const context = contextFor(names);
      for (const script of core) script.runInContext(context);
      if (request.diagramType === "zenuml") {
        if (plugins) zenuml = compile(plugins);
        if (!zenuml) throw new Error("Missing ZenUML scripts");
        for (const script of zenuml) script.runInContext(context);
      }
      const svg = await context.katanaRunMermaidRuntime(request);
      send({ svg });
    } catch (error) {
      send({ error: String(error?.message ?? error) });
    }
  }
}

main().catch((error) => {
  send({ error: String(error?.message ?? error) });
  process.exitCode = 1;
});
