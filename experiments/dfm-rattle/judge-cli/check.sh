#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
read -r -a prefix <<< "${BUILD_WRAPPER:-}"

build_target() {
    local start=$SECONDS status=0
    "${prefix[@]}" bazel build --jobs=1 "$@" || status=$?
    echo "build $* exit $status in $((SECONDS - start))s"
    return "$status"
}

echo 'step 1: prove library'
build_target //judge-cli:b3

echo 'step 2: proof bypass scan'
if rg -n -U --no-ignore '\b((proved|proves_on_build)\s*=\s*False|(unproved(_tests)?|axioms)\s*=|trusted\b|extern\b|sorry\b)|--unproved' \
        .bazelrc {judge,judge-cli}/{BUILD.bazel,src,proofs,specs}; then
    echo 'forbidden proof bypass' >&2
    exit 1
else
    status=$?
    [[ $status == 1 ]] || exit "$status"
fi

echo 'step 3: line and report tests'
python3 judge/gen_vectors.py --check
build_target //judge-cli:cli
python3 judge-cli/tests.py -v

echo 'step 4: reject planted faults in independent copies'
fault_dir=$(mktemp -d)
trap 'rm -rf -- "$fault_dir"' EXIT
check_fault() {
    local contract=$1 site=$2 replacement=$3 goal=$4 status
    local root="$fault_dir/$contract"
    mkdir "$root"
    cp -a judge-cli "$root/"
    local source="$root/judge-cli/src/lib.rt"
    [[ $(rg -Fxc "$site" "$source") == 1 ]] || {
        echo "changed fault site for $contract" >&2
        exit 1
    }
    sed -i "s@^$site\$@$replacement@" "$source"
    if build_target --package_path="$root:%workspace%" //judge-cli:b3 2>&1 | tee "$root/log"; then
        echo "$contract fault incorrectly proved" >&2
        exit 1
    else
        status=${PIPESTATUS[0]}
    fi
    if [[ $status != 1 ]] ||
       ! rg -q '^ERROR: .*Checking the theorem of //judge-cli:b3 failed' "$root/log" ||
       ! rg -Fq "$goal-goal" "$root/log"; then
        echo "unexpected $contract failure (exit $status), wanted $goal" >&2
        exit 1
    fi
    echo "$contract rejected at $goal"
}

# Add a spurious verdict after the loop. Drop the check for a missing result.
check_fault P2 '    judgments' '    judgments.push(Outcome::Pass); judgments' judge_lines-returns-clause-ordered
check_fault P3 \
    '    } else if required.is_empty() || results.is_empty() || required_match(required, results, true) {' \
    '    } else if required.is_empty() || results.is_empty() {' report-returns-clause-status

# The overlays share the output base. Leave the real theorem in place for review.
build_target //judge-cli:b3
