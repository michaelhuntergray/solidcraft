#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
module=$(cd "$here/.." && pwd)
cd "$module"

build() {
    if [[ -n "${BUILD_WRAPPER:-}" ]]; then
        # BUILD_WRAPPER is a command prefix, such as the shared heavy build wrapper.
        read -r -a prefix <<< "$BUILD_WRAPPER"
        "${prefix[@]}" bazel "$@"
    else
        bazel "$@"
    fi
}

echo 'step 1: proved library'
start=$SECONDS
build build --jobs=2 //judge:judge
echo "step 1 exit 0 in $((SECONDS - start))s"

echo 'step 2: proof bypass scan'
start=$SECONDS
if rg -n 'proved[[:space:]]*=[[:space:]]*False|axioms[[:space:]]*=[[:space:]]*\[' judge/BUILD.bazel judge/src judge/proofs; then
    echo 'forbidden proof bypass' >&2
    exit 1
fi
echo "step 2 exit 0 in $((SECONDS - start))s"

echo 'step 3: shared vectors'
start=$SECONDS
python3 judge/gen_vectors.py --check
build build --jobs=2 //judge:vectors
./bazel-bin/judge/vectors
echo "step 3 exit 0 in $((SECONDS - start))s"

echo 'step 4: planted boundary fault'
start=$SECONDS
fault_dir=$(mktemp -d)
trap 'rm -rf "$fault_dir"' EXIT
cp MODULE.bazel MODULE.bazel.lock .bazelrc .bazelversion "$fault_dir/"
if [[ -f user.bazelrc ]]; then cp user.bazelrc "$fault_dir/"; fi
cp -a judge "$fault_dir/judge"
if [[ $(rg -c 'value < low' "$fault_dir/judge/src/lib.rt") != 1 ]]; then
    echo 'fault site changed' >&2
    exit 1
fi
sed -i 's/value < low/value <= low/' "$fault_dir/judge/src/lib.rt"
if (cd "$fault_dir" && build build --jobs=2 //judge:judge) >"$fault_dir/build.log" 2>&1; then
    echo 'fault incorrectly proved' >&2
    exit 1
fi
if ! rg -q 'RattleTheorem|theorem' "$fault_dir/build.log"; then
    echo 'fault failed outside theorem step' >&2
    tail -40 "$fault_dir/build.log" >&2
    exit 1
fi
if rg -q 'syntax error|cannot find|No such file|not found|parse error' "$fault_dir/build.log"; then
    echo 'fault has syntax or missing-file error' >&2
    tail -40 "$fault_dir/build.log" >&2
    exit 1
fi
echo 'planted fault rejected by theorem step'
echo "step 4 exit 0 in $((SECONDS - start))s"
