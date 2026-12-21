// lang-reason: Node built-ins validate a portable ftree JSON fixture without a CAD build.
import { readFileSync } from 'node:fs';

function fail(message) { throw new Error(message); }
function ref(value, seen, owner) {
  if (!value || typeof value.name !== 'string' || !value.hint || !Array.isArray(value.hint.point)) fail(`${owner}: invalid Ref`);
  const creator = value.hint.feature ?? value.name.match(/^F\d+/)?.[0];
  if (!seen.has(creator)) fail(`${owner}: broken Ref ${value.name}`);
  if (value.hint.feature && !value.name.startsWith(value.hint.feature + ':')) fail(`${owner}: Ref creator mismatch`);
}
function check(tree) {
  if (tree.schema !== 'ftree-tree/1' || !Array.isArray(tree.features) || !Array.isArray(tree.params)) fail('invalid tree schema');
  if (tree.units?.length !== 'mm' || tree.units?.angle !== 'deg') fail('invalid units');
  const params = new Set();
  for (const p of tree.params) {
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(p.name) || params.has(p.name) || !['length','angle','count','ratio'].includes(p.kind) || typeof p.expr !== 'string') fail(`invalid parameter ${p.name}`);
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
    if (f.kind === 'draft' && f.mode === 'all_walls' && f.angle) counts.set('all_walls', (counts.get('all_walls') ?? 0) + 1);
    counts.set(f.kind, (counts.get(f.kind) ?? 0) + 1);
    if (f.intent) counts.set(f.intent, (counts.get(f.intent) ?? 0) + 1);
    seen.add(f.id);
  }
  for (const key of ['sketch','extrude','shell','all_walls','fillet','snap','pattern','plate','wall','boss','rib','latch']) if (!counts.has(key)) fail(`missing M1 feature ${key}`);
  for (const intent of ['boss', 'rib']) {
    const bases = tree.features.filter(f => f.intent === intent && f.kind === 'extrude');
    const instances = bases.reduce((sum, f) => {
      const sketch = tree.features.find(x => x.id === f.sketch);
      return sum + (sketch?.entities?.length ?? 0);
    }, 0);
    if (instances < 2) fail(`missing two ${intent} features`);
  }
  if (tree.features.filter(f => f.kind === 'snap').length !== 1) fail('expected one snap seed');
  if (tree.measure?.bodies !== 1 || !(tree.measure.volume_mm3?.min < tree.measure.volume_mm3?.max)) fail('invalid expected measure');
  for (const f of tree.features) if (f.intent) console.log(`${f.id} ${f.intent} (${f.kind})`);
}
try { check(JSON.parse(readFileSync(process.argv[2], 'utf8'))); }
catch (error) { console.error(error.message); process.exitCode = 1; }
