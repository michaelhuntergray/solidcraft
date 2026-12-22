#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
module=$(cd "$here/.." && pwd)
cd "$module"

read -r -a prefix <<< "${BUILD_WRAPPER:-}"
build_target() {
    "${prefix[@]}" bazel build --jobs=1 "$@"
}

echo 'step 1: proved library'
start=$SECONDS
build_target //judge:judge
echo "step 1 exit 0 in $((SECONDS - start))s"

echo 'step 2: proof bypass scan'
start=$SECONDS
if rg -n -U --no-ignore 'proved\s*=\s*False|axioms\s*=\s*\[' judge/BUILD.bazel judge/src judge/proofs judge/specs; then
    echo 'forbidden proof bypass' >&2
    exit 1
else
    status=$?
    [[ $status == 1 ]] || exit "$status"
fi
echo "step 2 exit 0 in $((SECONDS - start))s"

echo 'step 3: shared vectors'
start=$SECONDS
python3 judge/gen_vectors.py --check
build_target //judge:vectors
./bazel-bin/judge/vectors
echo "step 3 exit 0 in $((SECONDS - start))s"

echo 'step 4: planted boundary fault'
start=$SECONDS
fault_dir=$(mktemp -d)
trap 'rm -rf "$fault_dir"' EXIT
# Overlay just the package. Keep the module and dependency proofs in place.
cp -a judge "$fault_dir/judge"
if [[ $(rg -c 'value < low' "$fault_dir/judge/src/lib.rt") != 1 ]]; then
    echo 'fault site changed' >&2
    exit 1
fi
sed -i 's/value < low/value <= low/' "$fault_dir/judge/src/lib.rt"
if build_target --package_path="$fault_dir:%workspace%" //judge:judge 2>&1 | tee "$fault_dir/build.log"; then
    echo 'fault incorrectly proved' >&2
    exit 1
else
    status=${PIPESTATUS[0]}
fi
if [[ $status != 1 ]] ||
   ! rg -q '^ERROR: .*Checking the theorem of //judge:judge failed' "$fault_dir/build.log" ||
   ! rg -q 'judge-returns-clause-pass' "$fault_dir/build.log"; then
    echo "unexpected failure in fault build (exit $status)" >&2
    exit 1
fi
echo 'planted fault rejected by theorem step'
echo "step 4 exit 0 in $((SECONDS - start))s"
