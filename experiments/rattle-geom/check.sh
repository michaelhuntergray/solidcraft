#!/usr/bin/env bash
# T-4537 and T-4560, "Rattle geometry test (B10)": exits 0 only if all steps pass, for the tapered box
# and for the open shell.
# BUILD_WRAPPER: optional command put before each bazel command (empty by default).
# JOBS: the bazel --jobs value (2 by default).
set -euo pipefail
cd "$(dirname "$0")"

TRIMESH=trimesh==5.2.5
jobs=${JOBS:-2}
work=$(mktemp -d)
fault=
trap 'rm -rf "$work" ${fault:+"$fault"}' EXIT
# Inside the module, so that the fault copies reuse the built standard library.
fault=$(mktemp -d fault.XXXXXX)

fail() { echo "FAILED: $*" >&2; exit 1; }
bzl() { ${BUILD_WRAPPER:+"$BUILD_WRAPPER"} bazel "$@"; }
checker() { uv run --quiet --no-project --with "$TRIMESH" python tests/check_stl.py "$@"; }
shell_checker() { uv run --quiet --no-project --with "$TRIMESH" python tests/check_shell.py "$@"; }

# theorem_fails_on LOG TARGET FUNCTION GOAL: true only if LOG has the failed theorem step of TARGET, and
# the diagnostic of FUNCTION in it lists GOAL on its own goal line.
theorem_fails_on() {
    awk -v step="Checking the theorem of $2 failed:" -v goal="^    goal $4, line [0-9]+ : " \
        -v head="error: \`$3\` has goals that its tactic" '
        /^ERROR: / { at = index($0, step) ? 1 : 0; next }
        /^found [0-9]+ error/ { at = 0; next } # an error summary ends the step
        at && /^error: / { at = index($0, head) == 1 ? 2 : 1; next }
        at == 2 && /^$/ { at = 0 } # a blank line ends the diagnostic
        at == 2 && $0 ~ goal { found = 1 }
        END { exit !found }
    ' "$1"
}
echo "== 0. the log matcher, on two made-up logs"
theorem_fails_on tests/logs/target.log //geom:geom tapered_box returns-clause-closed || fail "the matcher missed the goal"
if theorem_fails_on tests/logs/summary-before-target.log //geom:geom tapered_box returns-clause-closed; then
    fail "the matcher took a goal after an error summary"
fi

echo "== 1. library build with the proofs; no proved = False and no axioms"
if grep -rnE 'proved *= *False|axioms *= *\[|unproved' geom; then
    fail "the library skips a proof or takes an axiom"
fi
bzl build --jobs="$jobs" //geom:geom

echo "== 2. write the STL files (the writer has no contract)"
bzl build --jobs="$jobs" //stl:stl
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
# The shell: width depth height wall floor
shells=("40000 30000 20000 2000 3000" "1000000 1000000 1000000 1 1" "7 9 1000000 3 999999")
n=0
for set in "${shells[@]}"; do
    n=$((n + 1))
    # shellcheck disable=SC2086
    ./bazel-bin/stl/stl $set >"$work/shell$n.stl"
done
# One set for each refused case: a size of 0, a wall that leaves no cavity, a floor that is not
# smaller than the height, a size above 1,000,000.
for set in "0 9 9 1 1" "9 0 9 1 1" "9 9 0 1 1" "9 9 9 0 1" "9 9 9 1 0" "10 11 9 5 1" "11 10 9 5 1" \
    "9 9 9 4294967295 1" "9 9 9 1 9" "1000001 9 9 1 1" "9 1000001 9 1 1" "9 9 1000001 1 1"; do
    status=0
    # shellcheck disable=SC2086
    ./bazel-bin/stl/stl $set >/dev/null 2>&1 || status=$?
    [ "$status" = 1 ] || fail "shell sizes $set: exit $status, want 1 (no mesh)"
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
n=0
for set in "${shells[@]}"; do
    n=$((n + 1))
    # shellcheck disable=SC2086
    shell_checker "$work/shell$n.stl" $set
done
{ head -n -8 "$work/shell1.stl"; tail -n 1 "$work/shell1.stl"; } >"$work/shell-open.stl"
# shellcheck disable=SC2086
if shell_checker "$work/shell-open.stl" ${shells[0]} >"$work/shell-open.log"; then
    fail "the shell check accepted an open mesh"
fi
grep -q 'not watertight' "$work/shell-open.log" || fail "the open shell was refused for another reason"
cat "$work/shell-open.log"

echo "== 5. planted faults: each one must fail its theorem"
# plant NAME SED_SCRIPT FUNCTION GOAL: break a copy of geom; its build must fail on the goal of that clause.
plant() {
    local dir="$fault/$1" log="$work/$1.log"
    mkdir "$dir"
    cp -r geom "$dir/geom"
    sed -i "$2" "$dir/geom/src/lib.rt"
    ! cmp -s geom/src/lib.rt "$dir/geom/src/lib.rt" || fail "the fault $1 was not planted"
    local status=0
    bzl build --jobs="$jobs" "//$dir/geom:geom" >"$log" 2>&1 || status=$?
    cat "$log"
    [ "$status" = 1 ] || fail "fault $1: the build gave exit $status, want 1"
    theorem_fails_on "$log" "//$dir/geom:geom" "$3" "$4" || fail "fault $1: the theorem did not fail on $3 $4"
}
# The two functions share some triangle lines, so the box faults are limited to the lines of tapered_box.
box='/fn tapered_box(/,/Some(Mesh/'
plant reversed "$box s/\[0, 2, 1\],/[0, 1, 2],/" tapered_box returns-clause-closed
# The edge pairing holds for no faces at all: only the triangle list refuses this one.
plant empty "$box{/let faces = /,/]);/c\\
    let faces = Vec::new();
}" tapered_box returns-clause-triangles
# The floor of the cavity: the first triangle of it, reversed.
plant shell-reversed 's/\[8, 9, 10\],/[8, 10, 9],/' open_shell returns-clause-closed

echo "PASS: all steps"
