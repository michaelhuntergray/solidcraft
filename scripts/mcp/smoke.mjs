#!/usr/bin/env node
// Headless MCP smoke: initialize, tools/list, find_commands, save.
// A successful save prints the native name of the file on disk, or the error text "save wrote no file".
// lang-reason: Node.js; the ticket asks for a Node smoke script and the unit test is node --test.
// Exit 0 only when tools/list holds measure, batch, call_command and export; otherwise 1.
// Default listing is the core set and omits export, so the server starts with --all-tools.

import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..', '..');
const commandsOut = path.join(here, 'commands.txt');
const DEFAULT_CLI = '/mnt/d/cad/verified/solidcraft-cli-0.68.0';
const REQUIRED_TOOLS = ['measure', 'batch', 'call_command', 'export'];
const WAIT_MS = 60000;
const CAD_ROOT = '/mnt/d/cad';

function fail(message) {
  process.stderr.write(`${message}\n`);
  process.exitCode = 1;
}

function resolveCli() {
  const fromArg = process.argv[2];
  if (fromArg && fromArg.trim()) return fromArg;
  const fromEnv = process.env.SOLIDCRAFT_CLI;
  if (fromEnv && fromEnv.trim()) return fromEnv;
  return DEFAULT_CLI;
}

function readVersion(cli) {
  const ran = spawnSync(cli, ['--version'], {
    encoding: 'utf8',
    timeout: WAIT_MS,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (ran.status === 0 && ran.stdout && ran.stdout.trim()) {
    return ran.stdout.trim().split('\n')[0];
  }
  const cargo = path.join(repoRoot, 'Cargo.toml');
  const text = fs.readFileSync(cargo, 'utf8');
  const match = text.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error('version missing: --version failed and Cargo.toml has no version');
  }
  return `Cargo.toml ${match[1]}`;
}

function writeCommands(cli) {
  if (fs.existsSync(commandsOut)) {
    const st = fs.lstatSync(commandsOut);
    if (st.isSymbolicLink()) {
      throw new Error('commands.txt is a symlink; refusing to write');
    }
  }
  const ran = spawnSync(cli, ['commands'], {
    encoding: 'utf8',
    timeout: WAIT_MS,
    stdio: ['ignore', 'pipe', 'pipe'],
    maxBuffer: 32 * 1024 * 1024,
  });
  if (ran.status !== 0) {
    throw new Error(`commands failed: status ${ran.status} ${ran.stderr || ''}`);
  }
  const tmp = `${commandsOut}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, ran.stdout, { encoding: 'utf8', flag: 'wx' });
  fs.renameSync(tmp, commandsOut);
}

function makeSaveDir() {
  const base = process.env.TMPDIR && process.env.TMPDIR.startsWith(CAD_ROOT)
    ? process.env.TMPDIR
    : path.join(CAD_ROOT, 'tmp');
  fs.mkdirSync(base, { recursive: true });
  return fs.mkdtempSync(path.join(base, 't4328-smoke-'));
}

function toolText(result) {
  if (!result) return '';
  if (result.isError) {
    const block = result.content && result.content[0];
    return (block && block.text) || JSON.stringify(result);
  }
  const block = result.content && result.content[0];
  if (block && typeof block.text === 'string') return block.text;
  return JSON.stringify(result);
}

function nativeNameOnDisk(saveDir) {
  let names;
  try {
    names = fs.readdirSync(saveDir);
  } catch (err) {
    return String(err && err.message ? err.message : err);
  }
  const designs = [];
  for (const name of names) {
    let st;
    try {
      st = fs.lstatSync(path.join(saveDir, name));
    } catch (err) {
      return String(err && err.message ? err.message : err);
    }
    if (!st.isFile()) continue;
    if (name.endsWith('.sc') || name.endsWith('.solidcraft')) designs.push(name);
  }
  if (designs.length === 0) return 'save wrote no file';
  designs.sort();
  return designs.join(' ');
}

class McpClient {
  constructor(child) {
    this.child = child;
    this.buf = '';
    this.nextId = 1;
    this.pending = new Map();
    this.stderr = '';
    child.stderr.on('data', (chunk) => {
      this.stderr += chunk.toString();
      if (this.stderr.length > 8000) this.stderr = this.stderr.slice(-8000);
    });
    child.stdout.on('data', (chunk) => this.#onData(chunk));
    child.on('error', (err) => this.#failAll(err));
    child.on('exit', (code, signal) => {
      this.#failAll(new Error(`mcp exited code=${code} signal=${signal}`));
    });
  }

  #onData(chunk) {
    this.buf += chunk.toString();
    let idx;
    while ((idx = this.buf.indexOf('\n')) >= 0) {
      const line = this.buf.slice(0, idx);
      this.buf = this.buf.slice(idx + 1);
      if (!line.trim()) continue;
      let msg;
      try {
        msg = JSON.parse(line);
      } catch {
        continue;
      }
      if (msg.id !== undefined && this.pending.has(msg.id)) {
        const { resolve, timer } = this.pending.get(msg.id);
        clearTimeout(timer);
        this.pending.delete(msg.id);
        resolve(msg);
      }
    }
  }

  #failAll(err) {
    for (const { reject, timer } of this.pending.values()) {
      clearTimeout(timer);
      reject(err);
    }
    this.pending.clear();
  }

  notify(method, params) {
    const body = params === undefined
      ? { jsonrpc: '2.0', method }
      : { jsonrpc: '2.0', method, params };
    this.child.stdin.write(`${JSON.stringify(body)}\n`);
  }

  request(method, params) {
    const id = this.nextId;
    this.nextId += 1;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`timeout waiting for ${method}`));
      }, WAIT_MS);
      this.pending.set(id, { resolve, reject, timer });
      const body = params === undefined
        ? { jsonrpc: '2.0', id, method }
        : { jsonrpc: '2.0', id, method, params };
      this.child.stdin.write(`${JSON.stringify(body)}\n`);
    });
  }
}

async function runMcp(cli, saveDir) {
  const child = spawn(cli, ['mcp', '--headless', '--all-tools', '--allow-path', saveDir], {
    stdio: ['pipe', 'pipe', 'pipe'],
    env: { ...process.env },
  });
  const client = new McpClient(child);
  try {
    const init = await client.request('initialize', {
      protocolVersion: '2025-06-18',
      capabilities: {},
      clientInfo: { name: 'solidcraft-mcp-smoke', version: '0' },
    });
    if (init.error) throw new Error(`initialize: ${JSON.stringify(init.error)}`);
    client.notify('notifications/initialized');
    const listed = await client.request('tools/list', {});
    if (listed.error) throw new Error(`tools/list: ${JSON.stringify(listed.error)}`);
    const tools = (((listed.result || {}).tools) || []).map((t) => t && t.name).filter(Boolean);
    const missing = REQUIRED_TOOLS.filter((name) => !tools.includes(name));

    const found = await client.request('tools/call', {
      name: 'find_commands',
      arguments: { query: 'box', limit: 5 },
    });
    if (found.error) throw new Error(`find_commands: ${JSON.stringify(found.error)}`);

    const savePath = path.join(saveDir, 'empty.sc');
    const saved = await client.request('tools/call', {
      name: 'save',
      arguments: { path: savePath },
    });
    let saveLine;
    if (saved.error) {
      saveLine = JSON.stringify(saved.error);
    } else if (saved.result && saved.result.isError) {
      saveLine = toolText(saved.result);
    } else {
      saveLine = nativeNameOnDisk(saveDir);
    }

    return { missing, saveLine, tools };
  } finally {
    try {
      child.stdin.end();
    } catch {
      // already closed
    }
    child.kill('SIGTERM');
    setTimeout(() => {
      try {
        child.kill('SIGKILL');
      } catch {
        // already gone
      }
    }, 2000).unref();
  }
}

async function main() {
  const cli = resolveCli();
  if (!fs.existsSync(cli)) {
    fail(`cli missing: ${cli}`);
    return;
  }
  const cliStat = fs.lstatSync(cli);
  if (!cliStat.isFile() && !cliStat.isSymbolicLink()) {
    fail(`cli is not a file: ${cli}`);
    return;
  }

  let version;
  try {
    version = readVersion(cli);
  } catch (err) {
    fail(String(err && err.message ? err.message : err));
    return;
  }
  process.stdout.write(`${version}\n`);

  try {
    writeCommands(cli);
  } catch (err) {
    fail(String(err && err.message ? err.message : err));
    return;
  }

  const saveDir = makeSaveDir();
  try {
    const { missing, saveLine } = await runMcp(cli, saveDir);
    process.stdout.write(`${saveLine}\n`);
    if (missing.length) {
      fail(`tools list missing: ${missing.join(', ')}`);
      return;
    }
    process.exitCode = 0;
  } catch (err) {
    fail(String(err && err.message ? err.message : err));
  }
}

main();
