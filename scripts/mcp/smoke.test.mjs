// covers: scripts/mcp/smoke.mjs exit code from the MCP tools list
// code: scripts/mcp/smoke.mjs
// class: unit
// owner: T-4328
// created: 2026-12-21
// why: a good tools list must exit 0; a list missing measure must exit 1; a save that writes no file must print save wrote no file, not empty.sc
// lang-reason: Node.js test runner; the smoke script is Node and this test needs no network and no model

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const smokePath = path.join(here, 'smoke.mjs');
const commandsPath = path.join(here, 'commands.txt');

const GOOD_TOOLS = ['measure', 'batch', 'call_command', 'export'];
const MISSING_MEASURE = ['batch', 'call_command', 'export'];

function labTmp() {
  const preferred = process.env.TMPDIR || '/mnt/d/cad/tmp';
  fs.mkdirSync(preferred, { recursive: true });
  return preferred;
}

function writeFakeCli(dir, tools) {
  const logPath = path.join(dir, 'mcp-methods.log');
  const fakePath = path.join(dir, 'fake-cli.mjs');
  const source = `#!/usr/bin/env node
import fs from 'node:fs';
import readline from 'node:readline';

const tools = ${JSON.stringify(tools)};
const logPath = ${JSON.stringify(logPath)};

function log(method) {
  fs.appendFileSync(logPath, method + '\\n');
}

const argv = process.argv.slice(2);
if (argv.includes('--version')) {
  process.stdout.write('fake-cli 0.0.0\\n');
  process.exit(0);
}
if (argv[0] === 'commands') {
  process.stdout.write('fake.command\\n');
  process.exit(0);
}
if (argv[0] !== 'mcp') {
  process.stderr.write('fake-cli: unknown args\\n');
  process.exit(2);
}

const rl = readline.createInterface({ input: process.stdin });
rl.on('line', (line) => {
  const text = line.trim();
  if (!text) return;
  let msg;
  try {
    msg = JSON.parse(text);
  } catch {
    return;
  }
  if (msg.method) log(msg.method);
  if (msg.method === 'notifications/initialized') return;
  if (msg.id === undefined) return;
  if (msg.method === 'initialize') {
    process.stdout.write(JSON.stringify({
      jsonrpc: '2.0',
      id: msg.id,
      result: {
        protocolVersion: '2025-06-18',
        capabilities: { tools: {} },
        serverInfo: { name: 'fake', version: '0' },
      },
    }) + '\\n');
    return;
  }
  if (msg.method === 'tools/list') {
    process.stdout.write(JSON.stringify({
      jsonrpc: '2.0',
      id: msg.id,
      result: { tools: tools.map((name) => ({ name, inputSchema: { type: 'object' } })) },
    }) + '\\n');
    return;
  }
  if (msg.method === 'tools/call') {
    const name = msg.params && msg.params.name;
    if (name === 'find_commands') {
      process.stdout.write(JSON.stringify({
        jsonrpc: '2.0',
        id: msg.id,
        result: { content: [{ type: 'text', text: '[]' }] },
      }) + '\\n');
      return;
    }
    if (name === 'save') {
      const saved = (msg.params && msg.params.arguments && msg.params.arguments.path) || 'empty.sc';
      process.stdout.write(JSON.stringify({
        jsonrpc: '2.0',
        id: msg.id,
        result: { content: [{ type: 'text', text: JSON.stringify({ path: saved }) }] },
      }) + '\\n');
      return;
    }
  }
  process.stdout.write(JSON.stringify({
    jsonrpc: '2.0',
    id: msg.id,
    error: { code: -32601, message: 'method not found' },
  }) + '\\n');
});
`;
  fs.writeFileSync(fakePath, source, { encoding: 'utf8', mode: 0o700 });
  fs.chmodSync(fakePath, 0o700);
  return { fakePath, logPath };
}

function runSmoke(fakePath) {
  const previous = fs.existsSync(commandsPath) ? fs.readFileSync(commandsPath) : null;
  try {
    const result = spawnSync(process.execPath, [smokePath, fakePath], {
      encoding: 'utf8',
      timeout: 15000,
      env: {
        ...process.env,
        TMPDIR: labTmp(),
        SOLIDCRAFT_CLI: fakePath,
      },
    });
    return result;
  } finally {
    if (previous) fs.writeFileSync(commandsPath, previous);
    else if (fs.existsSync(commandsPath)) fs.unlinkSync(commandsPath);
  }
}

function methodsSeen(logPath) {
  if (!fs.existsSync(logPath)) return [];
  return fs.readFileSync(logPath, 'utf8').split('\n').filter(Boolean);
}

test('good tools list exits 0', () => {
  const dir = fs.mkdtempSync(path.join(labTmp(), 't4328-good-'));
  try {
    const { fakePath, logPath } = writeFakeCli(dir, GOOD_TOOLS);
    const result = runSmoke(fakePath);
    assert.equal(result.error, undefined, String(result.error));
    assert.equal(result.status, 0, `stdout=${result.stdout}\nstderr=${result.stderr}`);
    assert.ok(methodsSeen(logPath).includes('tools/list'), 'fake server must receive tools/list');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('missing measure exits 1', () => {
  const dir = fs.mkdtempSync(path.join(labTmp(), 't4328-missing-'));
  try {
    const { fakePath, logPath } = writeFakeCli(dir, MISSING_MEASURE);
    const result = runSmoke(fakePath);
    assert.equal(result.error, undefined, String(result.error));
    assert.equal(result.status, 1, `stdout=${result.stdout}\nstderr=${result.stderr}`);
    assert.ok(methodsSeen(logPath).includes('tools/list'), 'fake server must receive tools/list');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('save reply claims success but no file exists prints save wrote no file', () => {
  const dir = fs.mkdtempSync(path.join(labTmp(), 't4328-nofile-'));
  try {
    const { fakePath, logPath } = writeFakeCli(dir, GOOD_TOOLS);
    const result = runSmoke(fakePath);
    assert.equal(result.error, undefined, String(result.error));
    assert.equal(result.status, 0, `stdout=${result.stdout}\nstderr=${result.stderr}`);
    assert.ok(methodsSeen(logPath).includes('tools/list'), 'fake server must receive tools/list');
    assert.match(result.stdout, /save wrote no file/, `stdout=${result.stdout}`);
    assert.equal(result.stdout.includes('empty.sc'), false, `stdout=${result.stdout}`);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
