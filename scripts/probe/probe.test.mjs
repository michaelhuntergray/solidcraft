// lang-reason: Node.js runs the probe and its fake stdio MCP server.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

test('probe records three answers from a fake MCP server', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'solidcraft-probe-'));
  const fake = path.join(dir, 'fake.mjs');
  fs.writeFileSync(fake, `#!/usr/bin/env node
let buf = '';
process.stdin.on('data', chunk => { buf += chunk; let i; while ((i = buf.indexOf('\\n')) >= 0) { const line = buf.slice(0,i); buf = buf.slice(i+1); const q = JSON.parse(line); if (!q.id) continue; let result = {}; if (q.method === 'tools/call') { const a = q.params.arguments; if (q.params.name === 'find_commands') result = {content:[{type:'text',text:JSON.stringify({matches:[{id:a.query,input:'valid'}]})}]}; else if (q.params.name === 'body_topology') result = {content:[{type:'text',text:JSON.stringify({edges:[{index:16,mid:[40,2,2]}]})}]}; else result = {content:[{type:'text',text:JSON.stringify({ok:true,command:a.id || q.params.name})}]}; } process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:q.id,result})+'\\n'); } });
`);
  fs.chmodSync(fake, 0o755);
  const output = path.join(dir, 'probe.json');
  const run = spawnSync(process.execPath, ['scripts/probe/probe.mjs'], { cwd: path.resolve('.'), env: { ...process.env, SOLIDCRAFT_CLI: fake, PROBE_OUTPUT: output }, encoding: 'utf8', timeout: 30000 });
  assert.equal(run.status, 0, run.stderr);
  const data = JSON.parse(fs.readFileSync(output, 'utf8'));
  for (const key of ['draft', 'fillet', 'undercut']) assert.ok(data[key]);
});
