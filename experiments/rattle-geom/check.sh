#!/usr/bin/env bash
# T-4537, "Rattle geometry test (B10)": exits 0 only if all 5 steps pass.
# BUILD_WRAPPER: optional command put before each bazel command (empty by default).
set -euo pipefail
cd "$(dirname "$0")"

TRIMESH=trimesh==5.2.5
work=$(mktemp -d)
fault=fault.tmp
trap 'rm -rf "$work" "$fault"' EXIT

fail() { echo "FAILED: $*" >&2; exit 1; }
bzl() { ${BUILD_WRAPPER:+"$BUILD_WRAPPER"} bazel "$@"; }
checker() { uv run --quiet --no-project --with "$TRIMESH" python tests/check_stl.py "$@"; }

echo "== 1. library build with the proofs; no proved = False and no axioms"
if grep -rnE 'proved *= *False|axioms *= *\[|unproved' geom; then
    fail "the library skips a proof or takes an axiom"
fi
bzl build --jobs=2 //geom:geom

echo "== 2. write the STL files (the writer has no contract)"
bzl build --jobs=2 //stl:stl
# width depth height inset
sets=("40000 30000 20000 2000" "1000000 1000000 1000000 0" "7 9 1000000 3")
n=0
for set in "${sets[@]}"; do
    n=$((n + 1))
    # shellcheck disable=SC2086
    ./bazel-bin/stl/stl $set >"$work/$n.stl"
done
for set in "0 9 9 0" "9 9 9 5" "1000001 9 9 0"; do
    status=0
    # shellcheck disable=SC2086
    ./bazel-bin/stl/stl $set >/dev/null 2>&1 || status=$?
    [ "$status" = 1 ] || fail "sizes $set: exit $status, want 1 (no mesh)"
done

echo "== 3 and 4. trimesh: closed, box and volume, for three sets (one with inset = 0)"
n=0
for set in "${sets[@]}"; do
    n=$((n + 1))
    # shellcheck disable=SC2086
    checker "$work/$n.stl" $set
done
# The check itself must refuse an open mesh: drop the last triangle (7 lines before endsolid).
{ head -n -8 "$work/1.stl"; tail -n 1 "$work/1.stl"; } >"$work/open.stl"
# shellcheck disable=SC2086
if checker "$work/open.stl" ${sets[0]} >"$work/open.log"; then
    fail "the check accepted an open mesh"
fi
grep -q 'not watertight' "$work/open.log" || fail "the open mesh was refused for another reason"
cat "$work/open.log"

echo "== 5. planted fault: one triangle reversed; the theorem must fail"
# The copy stays inside this module, so it reuses the built standard library.
rm -rf "$fault"
mkdir "$fault"
cp -r geom "$fault/geom"
sed -i 's/\[0, 2, 1\],/[0, 1, 2],/' "$fault/geom/src/lib.rt"
[ "$(diff geom/src/lib.rt "$fault/geom/src/lib.rt" | grep -c '^>')" = 1 ] || fail "the fault was not planted"
if bzl build --jobs=2 "//$fault/geom:geom" >"$work/fault.log" 2>&1; then
    cat "$work/fault.log"
    fail "the build passed with a reversed triangle"
fi
cat "$work/fault.log"
grep -q 'goal returns-clause-closed' "$work/fault.log" || fail "the build failed, but not on the closed theorem"

echo "PASS: all 5 steps"
