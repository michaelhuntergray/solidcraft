// lang-reason: Node built-ins validate a portable ftree JSON fixture without a CAD build.
import { readFileSync } from 'node:fs';

function fail(message) { throw new Error(message); }
function ref(value, seen, owner) {
  if (!value || typeof value.name !== 'string' || !value.hint || !Array.isArray(value.hint.point)) fail(`${owner}: invalid Ref`);
  const creator = value.hint.feature ?? value.name.match(/^F\d+/)?.[0];
  if (!seen.has(creator)) fail(`${owner}: broken Ref ${value.name}`);
  if (value.hint.feature && !value.name.startsWith(value.hint.feature + ':')) fail(`${owner}: Ref creator mismatch`);
  for (const id of value.name.match(/F[1-9]\d*/g) ?? []) if (!seen.has(id)) fail(`${owner}: broken Ref ${value.name}`);
}
const functions = new Set(['sqrt', 'abs', 'min', 'max', 'sin', 'cos', 'tan']);
const units = new Set(['mm', 'cm', 'm', 'in', 'deg', 'rad']);
function expression(value, known, owner) {
  if (typeof value !== 'string') fail(`${owner}: invalid expression`);
  for (const name of value.match(/[A-Za-z_][A-Za-z0-9_]*/g) ?? []) {
    if (!known.has(name) && !functions.has(name) && !units.has(name)) fail(`${owner}: undefined parameter ${name}`);
  }
}
const exprKeys = new Set(['offset','r','radius','distance','symmetric','taper','thickness','angle','length','width','catch_depth','catch_length','base_height','n','n1','n2','d1','d2']);
const pairKeys = new Set(['p0','p1','c','p']);
function nested(value, seen, known, owner, key = '') {
  if (key && exprKeys.has(key)) { expression(value, known, owner); return; }
  if (key && pairKeys.has(key) && Array.isArray(value)) { for (const part of value) expression(part, known, owner); return; }
  if (!value || typeof value !== 'object') return;
  if (typeof value.name === 'string' && value.hint) { ref(value, seen, owner); return; }
  for (const [childKey, child] of Object.entries(value)) nested(child, seen, known, owner, childKey);
}
function numericParam(tree, name) { return Number.parseFloat(tree.params.find(p => p.name === name)?.expr); }
function samePoint(a, b) { return JSON.stringify(a) === JSON.stringify(b); }
function check(tree) {
  if (tree.schema !== 'ftree-tree/1' || !Array.isArray(tree.features) || !Array.isArray(tree.params)) fail('invalid tree schema');
  if (tree.units?.length !== 'mm' || tree.units?.angle !== 'deg') fail('invalid units');
  const params = new Set();
  for (const p of tree.params) {
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(p.name) || params.has(p.name) || !['length','angle','count','ratio'].includes(p.kind) || typeof p.expr !== 'string') fail(`invalid parameter ${p.name}`);
    expression(p.expr, params, p.name);
    params.add(p.name);
  }
  const seen = new Set();
  const counts = new Map();
  for (const f of tree.features) {
    if (!/^F[1-9]\d*$/.test(f.id) || seen.has(f.id)) fail(`duplicate or invalid id ${f.id}`);
    if (f.parent && !seen.has(f.parent)) fail(`${f.id}: broken parent`);
    if (f.sketch && (!seen.has(f.sketch) || tree.features.find(x => x.id === f.sketch)?.kind !== 'sketch')) fail(`${f.id}: broken sketch`);
    for (const seed of f.seeds ?? []) if (!seen.has(seed)) fail(`${f.id}: broken seed ${seed}`);
    for (const r of [...(f.remove ?? []), ...(f.faces ?? []), ...(f.edges ?? []), ...(f.exclude ?? []), ...(f.at ? [f.at] : [])]) ref(r, seen, f.id);
    nested(f, seen, params, f.id);
    if (f.kind === 'draft' && f.mode === 'all_walls' && f.angle) counts.set('all_walls', (counts.get('all_walls') ?? 0) + 1);
    counts.set(f.kind, (counts.get(f.kind) ?? 0) + 1);
    if (f.intent) counts.set(f.intent, (counts.get(f.intent) ?? 0) + 1);
    seen.add(f.id);
  }
  for (const key of ['sketch','extrude','shell','all_walls','fillet','snap','pattern','plate','wall','boss','rib','latch']) if (!counts.has(key)) fail(`missing M1 feature ${key}`);
  for (const intent of ['boss', 'rib']) {
    const bases = tree.features.filter(f => f.intent === intent && f.kind === 'extrude');
    if (!bases.length || !tree.features.some(f => f.kind === 'pattern' && f.intent === intent && f.seeds?.includes(bases[0].id) && Number(f.linear?.n1) >= 2)) fail(`missing two ${intent} features`);
  }
  const topZ = numericParam(tree, 'H') - numericParam(tree, 't');
  const boss = tree.features.find(f => f.intent === 'boss' && f.kind === 'extrude');
  const bossSketch = tree.features.find(f => f.id === boss.sketch);
  if (bossSketch.plane?.face?.name !== 'F3:inner(F2:top)' || bossSketch.plane.face.hint.point[2] !== topZ || boss.flip === true) fail('boss sketch off top wall');
  const rib = tree.features.find(f => f.intent === 'rib' && f.kind === 'extrude');
  const ribSketch = tree.features.find(f => f.id === rib.sketch);
  const lines = ribSketch.entities?.map(e => e.line).filter(Boolean) ?? [];
  if (lines.length !== 4 || lines.some((line, i) => !samePoint(line.p1, lines[(i + 1) % lines.length].p0)) || !JSON.stringify(lines).includes('rib_width')) fail('open rib profile');
  const snaps = tree.features.filter(f => f.kind === 'snap');
  if (snaps.length !== 2) fail('expected two snap seeds');
  const halfX = numericParam(tree, 'L') / 2 - numericParam(tree, 't');
  const halfY = numericParam(tree, 'W') / 2 - numericParam(tree, 't');
  for (const snap of snaps) {
    const [x,y] = snap.at.hint.point;
    if (!((x === 0 && Math.abs(y) === halfY) || (y === 0 && Math.abs(x) === halfX))) fail('snap seed off wall');
    if (!tree.features.some(f => f.kind === 'pattern' && f.seeds?.includes(snap.id) && f.circular?.n === '2')) fail('missing opposite snap');
  }
  for (const f of tree.features) if (f.intent) console.log(`${f.id} ${f.intent} (${f.kind})`);
}
try {
  const path = process.argv[2];
  check(JSON.parse(readFileSync(path, 'utf8')));
  const measurePath = path.endsWith('.tree.json') ? path.replace(/\.tree\.json$/, '.measure.json') : path.replace(/\.json$/, '.measure.json');
  const measure = JSON.parse(readFileSync(measurePath, 'utf8'));
  if (measure.bodies !== 1 || !(measure.volume_mm3?.min < measure.volume_mm3?.max) || measure.bbox_mm?.min?.length !== 3 || measure.bbox_mm?.max?.length !== 3) fail('invalid expected measure');
}
catch (error) { console.error(error.message); process.exitCode = 1; }
