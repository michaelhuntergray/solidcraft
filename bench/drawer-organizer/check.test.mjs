// Tests for check.mjs, the fixture-only drawer measurement checker.
// Run: node --test bench/drawer-organizer/check.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const CHECK = join(here, "check.mjs");
const fixture = (name) => join(here, "fixtures", name);
const load = (name) => JSON.parse(readFileSync(fixture(name), "utf8"));

function run(args, input) {
  const r = spawnSync(process.execPath, [CHECK, ...args], { input, encoding: "utf8" });
  return { code: r.status, out: r.stdout, err: r.stderr, all: r.stdout + r.stderr };
}
const lines = (r) => r.all.split("\n").filter((l) => l.trim() !== "");
const failLines = (r) => lines(r).filter((l) => l.startsWith("FAIL"));

// A good measure reply with the volume and box edited in place.
function measure({ volume = 208008, size = [242, 162, 50], bodies = 1 } = {}) {
  const body = (name, v) => ({
    name,
    closed: true,
    volume_mm3: v,
    bbox: { min: [0, 0, 0], max: size },
  });
  const list = [];
  for (let i = 0; i < bodies; i++) list.push(body(`Body${i + 1}`, volume / bodies));
  return {
    body_count: bodies,
    bodies: list,
    total: { open_bodies_skipped: 0, volume_mm3: bodies ? volume : 0 },
  };
}
const viaStdin = (obj) => run([], JSON.stringify(obj));

test("good fixture exits 0, one PASS line per metric", () => {
  const r = run([fixture("good.json")]);
  assert.equal(r.code, 0, r.all);
  const l = lines(r);
  assert.equal(l.length, 4, r.all);
  assert.ok(l.every((x) => x.startsWith("PASS")), r.all);
  for (const m of ["volume", "bodies", "box", "max_dimension"]) {
    assert.equal(l.filter((x) => x.includes(m)).length, 1, `${m}: ${r.all}`);
  }
});

test("expected.json is the single source: volume computed from geometry is 208008", () => {
  const exp = JSON.parse(readFileSync(join(here, "expected.json"), "utf8"));
  assert.deepEqual(exp.outer_mm, [242, 162, 50]);
  assert.equal(exp.floor_mm, 2);
  assert.equal(exp.wall_mm, 2);
  assert.deepEqual(exp.compartments.count, [3, 2]);
  assert.deepEqual(exp.compartments.size_mm, [78, 78, 48]);
  assert.equal(exp.fillet_mm, 0);
  assert.equal(exp.max_dimension_mm, 250);
  assert.equal("volume_mm3" in exp, false, "volume must be computed, not stored");
  const r = run([fixture("good.json")]);
  assert.match(r.all, /208008/);
});

test("volume 1% high exits 1 naming volume", () => {
  const r = run([fixture("volume-high.json")]);
  assert.equal(r.code, 1, r.all);
  const f = failLines(r);
  assert.equal(f.length, 1, r.all);
  assert.match(f[0], /volume/);
});

test("volume 1% low exits 1 naming volume", () => {
  const r = run([fixture("volume-low.json")]);
  assert.equal(r.code, 1, r.all);
  const f = failLines(r);
  assert.equal(f.length, 1, r.all);
  assert.match(f[0], /volume/);
});

test("two bodies exits 1 naming bodies", () => {
  const r = run([fixture("bodies-2.json")]);
  assert.equal(r.code, 1, r.all);
  const f = failLines(r);
  assert.equal(f.length, 1, r.all);
  assert.match(f[0], /bodies/);
});

test("zero bodies exits 1 naming bodies", () => {
  const r = run([fixture("bodies-0.json")]);
  assert.equal(r.code, 1, r.all);
  assert.ok(failLines(r).some((x) => /bodies/.test(x)), r.all);
});

test("box 1 mm too long exits 1 naming box", () => {
  const r = run([fixture("box-long.json")]);
  assert.equal(r.code, 1, r.all);
  const f = failLines(r);
  assert.equal(f.length, 1, r.all);
  assert.match(f[0], /box/);
});

test("malformed fixture exits 2", () => {
  const r = run([fixture("malformed.json")]);
  assert.equal(r.code, 2, r.all);
});

test("unparseable JSON, empty input and a missing file exit 2", () => {
  assert.equal(run([], "{not json").code, 2);
  assert.equal(run([], "").code, 2);
  assert.equal(run([join(here, "fixtures", "no-such-file.json")]).code, 2);
  assert.equal(run(["--no-such-flag"], "{}").code, 2);
});

test("a wrong-typed measure reply exits 2", () => {
  const bad = measure();
  bad.bodies[0].bbox.max = [242, "162", 50];
  assert.equal(viaStdin(bad).code, 2);
  const noTotal = measure();
  delete noTotal.total;
  assert.equal(viaStdin(noTotal).code, 2);
  const nan = measure();
  nan.total.volume_mm3 = null;
  assert.equal(viaStdin(nan).code, 2);
});

test("stdin, '-' and a file path give the same verdict", () => {
  const text = readFileSync(fixture("good.json"), "utf8");
  const a = run([], text);
  const b = run(["-"], text);
  const c = run([fixture("good.json")]);
  assert.equal(a.code, 0);
  assert.equal(b.code, 0);
  assert.equal(c.code, 0);
  assert.equal(a.out, c.out);
  assert.equal(b.out, c.out);
});

test("volume tolerance boundary is 0.5%", () => {
  const E = 208008;
  assert.equal(viaStdin(measure({ volume: E * 1.0049 })).code, 0);
  assert.equal(viaStdin(measure({ volume: E * 0.9951 })).code, 0);
  assert.equal(viaStdin(measure({ volume: E * 1.005 })).code, 0, "exactly +0.5% passes");
  assert.equal(viaStdin(measure({ volume: E * 0.995 })).code, 0, "exactly -0.5% passes");
  assert.equal(viaStdin(measure({ volume: E * 1.0051 })).code, 1);
  assert.equal(viaStdin(measure({ volume: E * 0.9949 })).code, 1);
});

test("box tolerance boundary is 0.1 mm on each dimension", () => {
  for (const axis of [0, 1, 2]) {
    const size = (d) => {
      const s = [242, 162, 50];
      s[axis] += d;
      return s;
    };
    assert.equal(viaStdin(measure({ size: size(0.099) })).code, 0, `axis ${axis} +0.099`);
    assert.equal(viaStdin(measure({ size: size(-0.099) })).code, 0, `axis ${axis} -0.099`);
    assert.equal(viaStdin(measure({ size: size(0.1) })).code, 0, `axis ${axis} +0.1 passes`);
    assert.equal(viaStdin(measure({ size: size(-0.1) })).code, 0, `axis ${axis} -0.1 passes`);
    const hi = viaStdin(measure({ size: size(0.101) }));
    assert.equal(hi.code, 1, `axis ${axis} +0.101`);
    assert.match(failLines(hi).join("\n"), /box/);
    assert.equal(viaStdin(measure({ size: size(-0.101) })).code, 1, `axis ${axis} -0.101`);
  }
});

test("box is measured as size, wherever the part sits", () => {
  const m = measure();
  m.bodies[0].bbox = { min: [100, -50, 7], max: [342, 112, 57] };
  assert.equal(viaStdin(m).code, 0);
});

test("a box with the axes swapped fails box (no axis guessing)", () => {
  const r = viaStdin(measure({ size: [162, 242, 50] }));
  assert.equal(r.code, 1);
  assert.match(failLines(r).join("\n"), /box/);
});

test("max dimension 250 mm is enforced as its own metric", () => {
  // 251 long is also outside the box tolerance, so both lines fail.
  const r = viaStdin(measure({ size: [251, 162, 50] }));
  assert.equal(r.code, 1);
  const f = failLines(r).join("\n");
  assert.match(f, /box/);
  assert.match(f, /max_dimension/);
  // 250 exactly is inside the limit.
  const ok = lines(viaStdin(measure({ size: [250, 162, 50] }))).filter((x) => x.includes("max_dimension"));
  assert.equal(ok.length, 1);
  assert.ok(ok[0].startsWith("PASS"));
});

test("an open (non-closed) body has no volume and fails volume", () => {
  const m = measure();
  m.bodies[0].closed = false;
  m.bodies[0].volume_mm3 = null;
  m.total.volume_mm3 = 0;
  m.total.open_bodies_skipped = 1;
  const r = viaStdin(m);
  assert.equal(r.code, 1);
  assert.match(failLines(r).join("\n"), /volume/);
});

test("--expected reads another expectation file", () => {
  const exp = JSON.parse(readFileSync(join(here, "expected.json"), "utf8"));
  exp.outer_mm = [244, 162, 50];
  exp.compartments.size_mm = [79, 78, 48];
  // 4*? : 3*79 + 4*2 = 245, not 244, so this expectation is inconsistent: exit 2.
  const r = spawnSync(process.execPath, [CHECK, "--expected", "/dev/stdin", fixture("good.json")], {
    input: JSON.stringify(exp),
    encoding: "utf8",
  });
  assert.equal(r.status, 2, r.stdout + r.stderr);
});
