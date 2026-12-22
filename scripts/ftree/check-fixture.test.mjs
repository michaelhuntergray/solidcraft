// lang-reason: Node test exercises the fixture checker without a CAD build.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const fixture = new URL('../../fixtures/lid.tree.json', import.meta.url);
const measure = new URL('../../fixtures/lid.measure.json', import.meta.url);
const checker = new URL('./check-fixture.mjs', import.meta.url);
function check(tree) {
  const dir = mkdtempSync(join(tmpdir(), 'ftree-check-'));
  try {
    const path = join(dir, 'tree.json');
    writeFileSync(path, JSON.stringify(tree));
    writeFileSync(join(dir, 'tree.measure.json'), readFileSync(measure));
    return spawnSync(process.execPath, [fileURLToPath(checker), path], { encoding: 'utf8' });
  } finally { rmSync(dir, { recursive: true, force: true }); }
}

test('lid fixture passes and prints M1 intent', () => {
  const result = check(JSON.parse(readFileSync(fixture, 'utf8')));
  assert.equal(result.status, 0, result.stderr);
  for (const intent of ['plate', 'wall', 'boss', 'rib', 'latch']) assert.match(result.stdout, new RegExp(intent));
});

test('missing M1 feature fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features = tree.features.filter(f => f.kind !== 'draft');
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /missing M1 feature all_walls/);
});

test('duplicate id fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features[1].id = tree.features[0].id;
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /duplicate or invalid id F1/);
});

test('broken reference fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.kind === 'extrude').sketch = 'F999';
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /F2: broken sketch/);
});

test('undefined parameter in a feature fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.kind === 'shell').thickness = 'missing_wall';
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /undefined parameter missing_wall/);
});

test('undefined parameter in parameter expression fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.params.find(p => p.name === 't').expr = 'missing_wall';
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /undefined parameter missing_wall/);
});

test('nested reference fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.kind === 'sketch').plane = { face: { name: 'F999:top', hint: { point: [0, 0, 0], feature: 'F999' } }, offset: '0 mm' };
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /broken Ref F999:top/);
});

test('open rib profile fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  const rib = tree.features.find(f => f.id === 'F11');
  rib.entities = rib.entities.slice(0, 2);
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /open rib profile/);
});

test('snap seed off wall fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.id === 'F15').at.hint.point = [0, -48, 10];
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /snap seed off wall/);
});

test('boss sketch off top wall fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.id === 'F5').plane = 'XY';
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /boss sketch off top wall/);
});

test('nested extent reference fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.id === 'F6').extent = { to_face: { name: 'F999:top', hint: { point: [0, 0, 0] } } };
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /broken Ref F999:top/);
});

test('nested pattern reference fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.id === 'F7').linear.dir1 = { name: 'F999:top', hint: { point: [0, 0, 0] } };
  const result = check(tree);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /broken Ref F999:top/);
});
