#!/usr/bin/env node
// Drawer organizer measurement checker (fixture-only; no server, no kernel).
//
// Reads an `inspect.measure` reply (JSON: body_count, bodies[] with volume_mm3 and
// bbox {min,max}, total.volume_mm3) from a file or stdin and checks it against
// expected.json, the single source for the design.
//
//   node check.mjs [--expected expected.json] [measure.json | -]
//
// One line per metric: "PASS|FAIL <metric>: <detail>".
// Exit 0: every metric passes. 1: a metric fails. 2: bad input or bad usage.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

class InputError extends Error {}

const EPS = 1e-9; // float slack so a value exactly on a limit passes

const isNum = (x) => typeof x === "number" && Number.isFinite(x);
const isVec3 = (v) => Array.isArray(v) && v.length === 3 && v.every(isNum);
const fmt = (n) => String(Math.round(n * 1e4) / 1e4);

function parseJson(text, what) {
  if (text.trim() === "") throw new InputError(`${what}: empty input`);
  try {
    return JSON.parse(text);
  } catch (e) {
    throw new InputError(`${what}: not valid JSON (${e.message})`);
  }
}

// The expected design, validated, with the solid volume computed from geometry.
export function loadExpected(raw) {
  const bad = (m) => new InputError(`expected: ${m}`);
  if (raw === null || typeof raw !== "object") throw bad("not an object");
  const { outer_mm: outer, floor_mm: floor, wall_mm: wall, compartments: c, fillet_mm: fillet } = raw;
  if (!isVec3(outer) || outer.some((x) => x <= 0)) throw bad("outer_mm must be three positive numbers");
  if (!isNum(floor) || floor <= 0) throw bad("floor_mm must be a positive number");
  if (!isNum(wall) || wall <= 0) throw bad("wall_mm must be a positive number");
  if (!c || !Array.isArray(c.count) || c.count.length !== 2 || !c.count.every((n) => Number.isInteger(n) && n > 0)) {
    throw bad("compartments.count must be [nx, ny] positive integers");
  }
  if (!isVec3(c.size_mm) || c.size_mm.some((x) => x <= 0)) throw bad("compartments.size_mm must be three positive numbers");
  if (fillet !== 0) throw bad("fillet_mm must be 0 (no fillets)");
  if (!isNum(raw.max_dimension_mm) || raw.max_dimension_mm <= 0) throw bad("max_dimension_mm must be a positive number");
  const tol = raw.tolerance;
  if (!tol || !isNum(tol.volume_relative) || tol.volume_relative < 0 || !isNum(tol.box_mm) || tol.box_mm < 0) {
    throw bad("tolerance.volume_relative and tolerance.box_mm must be non-negative numbers");
  }
  if (!Number.isInteger(raw.bodies) || raw.bodies < 0) throw bad("bodies must be a non-negative integer");

  const [nx, ny] = c.count;
  const [cx, cy, cz] = c.size_mm;
  // The outer size must follow from the compartments, walls and floor.
  const want = [nx * cx + (nx + 1) * wall, ny * cy + (ny + 1) * wall, floor + cz];
  for (let i = 0; i < 3; i++) {
    if (Math.abs(want[i] - outer[i]) > EPS) {
      throw bad(`outer_mm[${i}] is ${outer[i]} but compartments, walls and floor give ${want[i]}`);
    }
  }
  const volume = outer[0] * outer[1] * outer[2] - nx * ny * cx * cy * cz;
  return {
    outer,
    maxDimension: raw.max_dimension_mm,
    volumeRelTol: tol.volume_relative,
    boxTol: tol.box_mm,
    bodies: raw.bodies,
    volume,
  };
}

// The measure reply, validated.
function readMeasure(m) {
  const bad = (x) => new InputError(`measure: ${x}`);
  if (m === null || typeof m !== "object" || Array.isArray(m)) throw bad("not an object");
  if (!Number.isInteger(m.body_count) || m.body_count < 0) throw bad("body_count must be a non-negative integer");
  if (!Array.isArray(m.bodies)) throw bad("bodies must be an array");
  if (!m.total || !isNum(m.total.volume_mm3)) throw bad("total.volume_mm3 must be a number");
  m.bodies.forEach((b, i) => {
    if (b === null || typeof b !== "object") throw bad(`bodies[${i}] is not an object`);
    if (!b.bbox || !isVec3(b.bbox.min) || !isVec3(b.bbox.max)) throw bad(`bodies[${i}].bbox.min/max must be [x, y, z] numbers`);
    if (b.bbox.max.some((v, k) => v < b.bbox.min[k])) throw bad(`bodies[${i}].bbox has max below min`);
    if (b.volume_mm3 !== null && b.volume_mm3 !== undefined && !isNum(b.volume_mm3)) {
      throw bad(`bodies[${i}].volume_mm3 must be a number or null`);
    }
  });
  if (m.bodies.length !== m.body_count) throw bad(`body_count ${m.body_count} but ${m.bodies.length} bodies listed`);
  return m;
}

// Union box of all bodies, as a size.
function boxSize(bodies) {
  if (bodies.length === 0) return null;
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (const b of bodies) {
    for (let k = 0; k < 3; k++) {
      min[k] = Math.min(min[k], b.bbox.min[k]);
      max[k] = Math.max(max[k], b.bbox.max[k]);
    }
  }
  return max.map((v, k) => v - min[k]);
}

// One result per metric: {metric, ok, detail}.
export function check(measure, exp) {
  const m = readMeasure(measure);
  const results = [];
  const add = (metric, ok, detail) => results.push({ metric, ok, detail });

  // volume
  const hasBodies = m.body_count > 0;
  const volume = m.total.volume_mm3;
  if (!hasBodies || volume <= 0) {
    add("volume", false, `no volume measured (expected ${fmt(exp.volume)} mm3)`);
  } else {
    const rel = (volume - exp.volume) / exp.volume;
    const ok = Math.abs(rel) <= exp.volumeRelTol + EPS;
    add(
      "volume",
      ok,
      `${fmt(volume)} mm3, expected ${fmt(exp.volume)} mm3, off by ${fmt(rel * 100)}% (limit ${fmt(exp.volumeRelTol * 100)}%)`,
    );
  }

  // bodies
  add("bodies", m.body_count === exp.bodies, `${m.body_count}, expected ${exp.bodies}`);

  // box and max_dimension
  const size = boxSize(m.bodies);
  if (!size) {
    add("box", false, `no bounding box (expected ${exp.outer.map(fmt).join(" x ")} mm)`);
    add("max_dimension", false, `no bounding box (limit ${fmt(exp.maxDimension)} mm)`);
  } else {
    const diff = size.map((v, k) => v - exp.outer[k]);
    const ok = diff.every((d) => Math.abs(d) <= exp.boxTol + EPS);
    add(
      "box",
      ok,
      `${size.map(fmt).join(" x ")} mm, expected ${exp.outer.map(fmt).join(" x ")} mm, off by ${diff.map(fmt).join(", ")} mm (limit ${fmt(exp.boxTol)} mm)`,
    );
    const longest = Math.max(...size);
    add("max_dimension", longest <= exp.maxDimension + EPS, `${fmt(longest)} mm, limit ${fmt(exp.maxDimension)} mm`);
  }
  return results;
}

function parseArgs(argv) {
  let expected = null;
  let input = null;
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--expected") {
      expected = argv[++i];
      if (!expected) throw new InputError("usage: --expected needs a path");
    } else if (a === "-") {
      input = "-";
    } else if (a.startsWith("-")) {
      throw new InputError(`usage: unknown option ${a}`);
    } else if (input === null) {
      input = a;
    } else {
      throw new InputError("usage: one input only");
    }
  }
  return { expected, input: input ?? "-" };
}

function readText(path, what) {
  try {
    return readFileSync(path === "-" ? 0 : path, "utf8");
  } catch (e) {
    throw new InputError(`${what}: cannot read ${path === "-" ? "stdin" : path} (${e.code ?? e.message})`);
  }
}

function main(argv) {
  try {
    const { expected, input } = parseArgs(argv);
    const expPath = expected ?? join(dirname(fileURLToPath(import.meta.url)), "expected.json");
    const exp = loadExpected(parseJson(readText(expPath, "expected"), "expected"));
    const results = check(parseJson(readText(input, "measure"), "measure"), exp);
    for (const r of results) console.log(`${r.ok ? "PASS" : "FAIL"} ${r.metric}: ${r.detail}`);
    return results.every((r) => r.ok) ? 0 : 1;
  } catch (e) {
    if (!(e instanceof InputError)) throw e;
    console.error(`ERROR ${e.message}`);
    return 2;
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  process.exitCode = main(process.argv.slice(2));
}
