#!/usr/bin/env node
// Drawer organizer benchmark: build the tray on a headless SolidCraft MCP server
// (one batch call from model.json), measure it, judge it with check.mjs.
// lang-reason: Node.js; the ticket asks for a script beside check.mjs, tested with node --test.
//
//   node run.mjs [--cli <solidcraft-cli>] [--out last-run.json]
//
// The cli also comes from SOLIDCRAFT_CLI; a .mjs cli runs with this Node (the tests' fake).
// Exit: check.mjs's code (0 pass, 1 metric fails, 2 bad reply); 2 if the server or a step fails.
import { spawn, spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const DEFAULT_CLI = "/mnt/d/cad/verified/solidcraft-cli-0.68.0";
const WAIT_MS = 60000;
const here = dirname(fileURLToPath(import.meta.url));

function startServer(cli) {
  const args = ["mcp", "--headless"];
  const child = cli.endsWith(".mjs") ? spawn(process.execPath, [cli, ...args]) : spawn(cli, args);
  const pending = new Map();
  let nextId = 1;
  let stderr = "";
  let dead = null;
  const die = (why) => {
    dead ??= new Error(`${why}${stderr ? `: ${stderr.trim()}` : ""}`);
    for (const p of pending.values()) p.reject(dead);
    pending.clear();
  };
  child.on("error", (e) => die(`cannot start ${cli}: ${e.message}`));
  child.on("close", (code, signal) => die(`server exited, code=${code} signal=${signal}`));
  child.stdin.on("error", () => {}); // the close event reports the death
  child.stderr.on("data", (d) => (stderr = (stderr + d).slice(-4000)));
  createInterface({ input: child.stdout }).on("line", (line) => {
    let m;
    try {
      m = JSON.parse(line);
    } catch {
      return; // not a protocol line
    }
    const p = pending.get(m.id);
    if (!p) return;
    pending.delete(m.id);
    if (m.error) p.reject(new Error(JSON.stringify(m.error)));
    else p.resolve(m.result);
  });
  const send = (body) => child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...body })}\n`);
  const request = (method, params) =>
    new Promise((resolve, reject) => {
      if (dead) return reject(dead);
      const id = nextId++;
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`timeout waiting for ${method}`));
      }, WAIT_MS);
      pending.set(id, {
        resolve: (v) => (clearTimeout(timer), resolve(v)),
        reject: (e) => (clearTimeout(timer), reject(e)),
      });
      send({ id, method, params });
    });
  return { request, notify: (method) => send({ method }), stop: () => child.kill() };
}

async function callTool(server, name, args) {
  const result = await server.request("tools/call", { name, arguments: args });
  const text = result?.content?.[0]?.text ?? "";
  if (result?.isError) throw new Error(`${name}: ${text || JSON.stringify(result)}`);
  return text;
}

async function measureTray(cli, model) {
  const server = startServer(cli);
  try {
    await server.request("initialize", {
      protocolVersion: "2025-06-18",
      capabilities: {},
      clientInfo: { name: "drawer-organizer-bench", version: "0" },
    });
    server.notify("notifications/initialized");
    await callTool(server, "batch", model);
    return await callTool(server, "measure", {});
  } finally {
    server.stop();
  }
}

async function main() {
  const { values } = parseArgs({ options: { cli: { type: "string" }, out: { type: "string" } } });
  const cli = values.cli || process.env.SOLIDCRAFT_CLI || DEFAULT_CLI;
  const out = values.out || join(here, "last-run.json");
  const model = JSON.parse(readFileSync(join(here, "model.json"), "utf8"));

  const start = performance.now();
  const measure = await measureTray(cli, model);
  const elapsed = Math.round(performance.now() - start);

  const check = spawnSync(process.execPath, [join(here, "check.mjs"), "-"], { input: measure, encoding: "utf8" });
  if (check.status === null) throw new Error(`check.mjs did not finish: ${check.error?.message ?? check.signal}`);
  process.stdout.write(check.stdout);
  process.stderr.write(check.stderr);
  console.log(`elapsed: ${elapsed} ms`);
  writeFileSync(out, `${JSON.stringify({ elapsed_ms: elapsed, exit_code: check.status, finished_at: new Date().toISOString() }, null, 2)}\n`);
  process.exitCode = check.status;
}

main().catch((e) => {
  console.error(e.message);
  process.exitCode = 2;
});
