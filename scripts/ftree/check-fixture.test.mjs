// lang-reason: Node test exercises the fixture checker without a CAD build.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const fixture = new URL('../../fixtures/lid.tree.json', import.meta.url);
const checker = new URL('./check-fixture.mjs', import.meta.url);
function check(tree) {
  const dir = mkdtempSync(join(tmpdir(), 'ftree-check-'));
  try {
    const path = join(dir, 'tree.json');
    writeFileSync(path, JSON.stringify(tree));
    return spawnSync(process.execPath, [checker.pathname, path], { encoding: 'utf8' });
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
  assert.notEqual(check(tree).status, 0);
});

test('duplicate id fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features[1].id = tree.features[0].id;
  assert.notEqual(check(tree).status, 0);
});

test('broken reference fails', () => {
  const tree = JSON.parse(readFileSync(fixture, 'utf8'));
  tree.features.find(f => f.kind === 'extrude').sketch = 'F999';
  assert.notEqual(check(tree).status, 0);
});
