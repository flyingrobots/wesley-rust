import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

const [bindingsPath, wasmPath, cliPath] = process.argv.slice(2);
assert.ok(bindingsPath && wasmPath && cliPath, "supply the bindings, Wasm artifact, and CLI");
const { default: initialize, emitRust } = await import(pathToFileURL(bindingsPath).href);
await initialize({ module_or_path: await readFile(wasmPath) });

const ir = await readFile(new URL("../test/fixtures/rust-emitter/browser-model.ir.json", import.meta.url), "utf8");
const cli = spawnSync(cliPath, ["--human"], { input: ir, encoding: "utf8", timeout: 10000 });
assert.equal(cli.status, 0, cli.stderr);
assert.match(cli.stdout, /pub struct Product/, "the CLI oracle must emit the fixture model");
assert.equal(emitRust(ir), cli.stdout, "the browser model must equal the CLI output");

assert.throws(() => emitRust("{"), /Invalid Wesley IR/);
assert.throws(
  () => emitRust(JSON.stringify({ version: "99.0.0", types: [] })),
  /unsupported.*99\.0\.0/i,
);
assert.equal(emitRust(ir), cli.stdout, "the binding must still work after input errors");
