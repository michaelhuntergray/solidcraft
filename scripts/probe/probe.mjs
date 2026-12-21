#!/usr/bin/env node
// lang-reason: Node.js uses the existing stdio MCP protocol without dependencies.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const cli = process.env.SOLIDCRAFT_CLI || '/mnt/d/cad/verified/solidcraft-cli-0.68.0';
const output = process.env.PROBE_OUTPUT || path.join(import.meta.dirname, 'probe.json');
const fixture = JSON.parse(fs.readFileSync(path.join(import.meta.dirname, 'fixture.json'), 'utf8'));
if (fs.existsSync(output)) fs.unlinkSync(output);
const waitMs = Number(process.env.PROBE_TIMEOUT_MS || 60000);
const child = spawn(cli, ['mcp', '--headless', '--all-tools'], { stdio: ['pipe', 'pipe', 'pipe'] });
let buffer = '', next = 1, stderr = '';
const pending = new Map();
child.stderr.on('data', b => { stderr += b; });
child.stdout.on('data', b => {
  buffer += b;
  let i;
  while ((i = buffer.indexOf('\n')) >= 0) {
    const line = buffer.slice(0, i); buffer = buffer.slice(i + 1);
    let msg;
    try { msg = JSON.parse(line); } catch { continue; }
    const p = pending.get(msg.id);
    if (p) { clearTimeout(p.timer); pending.delete(msg.id); p.resolve(msg); }
  }
});
child.on('error', e => { for (const p of pending.values()) p.reject(e); pending.clear(); });
child.on('exit', code => { for (const p of pending.values()) p.reject(new Error(`MCP exit ${code}: ${stderr}`)); pending.clear(); });
function request(method, params) {
  const id = next++;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { pending.delete(id); reject(new Error(`timeout: ${method}`)); }, waitMs);
    pending.set(id, { resolve, reject, timer });
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  });
}
async function tool(name, args) {
  const r = await request('tools/call', { name, arguments: args });
  if (r.error) return { error: r.error };
  const result = r.result || {};
  const raw = result.content?.find(x => typeof x.text === 'string')?.text;
  if (raw === undefined || raw === '') return { error: 'empty tool reply' };
  let value;
  try { value = JSON.parse(raw); } catch { return { error: `non-JSON tool reply: ${raw}` }; }
  return result.isError ? { error: value } : value;
}
function answer(value, command) {
  if (value?.error) return { command, error: value.error };
  if (value && Number.isInteger(value.feature) &&
      (value.changed_bodies?.length || value.created_bodies?.length)) return { result: 'yes', command };
  return { command, error: value || 'missing result' };
}
function batchAnswer(value, command, count, body) {
  if (value?.ok === true && value.completed === count && value.results?.length === count &&
      value.results.at(-1)?.changed_bodies?.includes(body)) return { result: 'yes', command };
  return { command, error: value?.error || value || 'missing batch result' };
}
async function command(id, params) { return tool('call_command', { id, params }); }
async function checked(id, params) {
  const found = await tool('find_commands', { query: id, limit: 5, detail: true });
  if (!found.matches?.some(x => x.id === id)) throw new Error(`find_commands did not confirm ${id}: ${JSON.stringify(found)}`);
  return command(id, params);
}
async function batch(steps) {
  return tool('batch', { commands: steps.map(([id, params]) => ({ command: id, params })) });
}
async function main() {
  const init = await request('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'solidcraft-probe', version: '1' } });
  if (init.error) throw new Error(JSON.stringify(init.error));
  child.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n');
  const data = {};
  const [length, width, height] = fixture.box;
  await checked('solid.box', { length, width, height });
  data.draft = answer(await checked('solid.draft', { faces: [[10, 0, 10]], angle: fixture.draft_angle, neutral: 'XY' }), 'solid.draft');
  await checked('solid.box', { length, width, height, corner: [30, 0, 0] });
  const shell = await checked('solid.shell', { faces: [[40, 10, 20]], thickness: fixture.wall, body: 'Body2' });
  const beforeRibs = await tool('measure', { body: 'Body2', summary: true });
  const ribSteps = [
    ['sketch.create', { plane: { origin: [0, 10, 0], x_dir: [1, 0, 0], y_dir: [0, 0, 1] }, name: 'RibSketch' }],
    ['sketch.line', { points: [[33, 4], [47, 4]], ids: ['rib1'] }],
    ['sketch.line', { points: [[33, 12], [47, 12]], ids: ['rib2'] }],
    ['sketch.finish', {}],
    ['solid.rib', { sketch: 'RibSketch', curves: ['rib1'], thickness: fixture.rib_thickness }],
    ['solid.rib', { sketch: 'RibSketch', curves: ['rib2'], thickness: fixture.rib_thickness }],
  ];
  for (const [id] of ribSteps) await tool('find_commands', { query: id, limit: 5, detail: true });
  const ribs = await batch(ribSteps);
  const afterRibs = await tool('measure', { body: 'Body2', summary: true });
  const ribResults = ribs?.results?.slice(-2);
  if (!Number.isInteger(shell?.feature) || !shell.changed_bodies?.includes('Body2') ||
      ribs?.ok !== true || ribs.completed !== ribSteps.length || ribResults?.length !== 2 ||
      !ribResults.every(x => Number.isInteger(x.feature) && x.changed_bodies?.includes('Body2')) ||
      !(afterRibs?.total?.volume_mm3 > beforeRibs?.total?.volume_mm3))
    data.fillet = { command: 'solid.shell or batch ribs', error: shell?.error || ribs?.error || 'ribs did not add measured volume' };
  else {
    const topology = await tool('body_topology', { body: 'Body2' });
    const edges = topology.edges?.filter(e => {
      const names = e.name?.split('|') || [];
      return names.length === 2 &&
        (names.every(n => n.includes('inner(')) ||
         (names.some(n => n.includes('inner(F3:-z)')) && names.some(n => /F6:(end|start)/.test(n))));
    }).map(e => ({ body: 'Body2', index: e.index })) || [];
    if (edges.length === 0) throw new Error(`no inside wall edges: ${JSON.stringify(topology)}`);
    data.fillet = answer(await checked('solid.fillet', { edges, radius: fixture.fillet_radius }), 'solid.fillet');
  }
  const undercut = await batch([
    ['solid.box', { length: 20, width: 20, height: 20, corner: [60, 0, 0] }],
    ['solid.box', { length: 8, width: 8, height: 5, corner: [80, 6, 6], operation: 'join' }],
    ['solid.box', { ...fixture.undercut_cut, operation: 'cut' }],
  ]);
  data.undercut = batchAnswer(undercut, 'batch side undercut', 3, 'Body3');
  fs.writeFileSync(output, JSON.stringify(data, null, 2) + '\n');
  console.log(JSON.stringify(data));
}
main().catch(e => { console.error(e); process.exitCode = 1; }).finally(() => { child.stdin.end(); child.kill(); });
