// lang-reason: Node.js; the ticket asks for node --test on the benchmark runner.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const good = readFileSync(join(here, "fixtures", "good.json"), "utf8");
const bad = readFileSync(join(here, "fixtures", "volume-low.json"), "utf8");
const model = JSON.parse(readFileSync(join(here, "model.json"), "utf8"));

// A fake MCP server: logs each tools/call and replies with canned results.
const FAKE = `
import { appendFileSync } from "node:fs";
import { createInterface } from "node:readline";
const { FAKE_LOG, FAKE_MEASURE, FAKE_MODE } = process.env;
if (FAKE_MODE === "die") process.exit(3);
createInterface({ input: process.stdin }).on("line", (line) => {
  const m = JSON.parse(line);
  if (m.id === undefined) return;
  let result = {};
  if (m.method === "tools/call") {
    appendFileSync(FAKE_LOG, JSON.stringify(m.params) + "\\n");
    const fail = FAKE_MODE === "batch-error" && m.params.name === "batch";
    const text = m.params.name === "measure" ? FAKE_MEASURE : fail ? "step 2 solid.box: boom" : "{}";
    result = { content: [{ type: "text", text }], isError: fail };
  }
  process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: m.id, result }) + "\\n");
});
`;

function run(measure, mode = "") {
  const dir = mkdtempSync(join(tmpdir(), "drawer-run-"));
  try {
    const cli = join(dir, "fake.mjs");
    const log = join(dir, "calls.log");
    const out = join(dir, "last-run.json");
    writeFileSync(cli, FAKE);
    const ran = spawnSync(process.execPath, [join(here, "run.mjs"), "--cli", cli, "--out", out], {
      encoding: "utf8",
      timeout: 30000,
      env: { ...process.env, FAKE_LOG: log, FAKE_MEASURE: measure, FAKE_MODE: mode },
    });
    const calls = existsSync(log) ? readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l)) : [];
    const last = existsSync(out) ? JSON.parse(readFileSync(out, "utf8")) : null;
    return { ...ran, calls, last };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("sends one batch from model.json, then measure; exit 0; records the time", () => {
  const r = run(good);
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(r.calls.map((c) => c.name), ["batch", "measure"]);
  assert.deepEqual(r.calls[0].arguments, model);
  assert.match(r.stdout, /^PASS volume/m);
  assert.match(r.stdout, /^elapsed: \d+ ms$/m);
  assert.ok(Number.isInteger(r.last.elapsed_ms) && r.last.elapsed_ms >= 0);
  assert.equal(r.last.exit_code, 0);
});

test("exits with the check's code when a metric fails", () => {
  const r = run(bad);
  assert.equal(r.status, 1, r.stderr);
  assert.match(r.stdout, /^FAIL volume/m);
  assert.equal(r.last.exit_code, 1);
});

test("a batch error exits 2 with the server message and writes no time", () => {
  const r = run(good, "batch-error");
  assert.equal(r.status, 2);
  assert.match(r.stderr, /step 2 solid\.box: boom/);
  assert.equal(r.last, null);
});

test("a server that dies exits 2", () => {
  const r = run(good, "die");
  assert.equal(r.status, 2);
  assert.match(r.stderr, /exited/);
  assert.equal(r.last, null);
});
