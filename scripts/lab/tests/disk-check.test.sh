#!/usr/bin/env bash
# Tests scripts/lab/disk-check.sh with a fake df: no real disk is read.
# Cases: /mnt/d under the floor exits 1, / under 5 GB exits 1, both fine exits 0,
# and `after` reports how much the build used on /.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
script="$here/../disk-check.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Fake df: prints POSIX `df -Pk` output; sizes come from FAKE_ROOT_KB and FAKE_DATA_KB.
fake="$tmp/df"
# shellcheck disable=SC2016  # the fake script must keep its $ unexpanded
printf '%s\n' \
  '#!/usr/bin/env bash' \
  'mount=${@: -1}' \
  'case "$mount" in' \
  '  /) kb=$FAKE_ROOT_KB ;;' \
  '  *) kb=$FAKE_DATA_KB ;;' \
  'esac' \
  'echo "Filesystem 1024-blocks Used Available Capacity Mounted on"' \
  'case "$mount:${FAKE_MODE:-}" in' \
  '  /:root-missing | /mnt/d:data-missing) exit 0 ;;' \
  '  /mnt/d:data-unmounted) echo "fake 2000000000 1 $kb 1% /" ;;' \
  '  /mnt/d:data-garbage) echo "fake 2000000000 1 lots 1% $mount" ;;' \
  '  *) echo "fake 2000000000 1 $kb 1% $mount" ;;' \
  'esac' >"$fake"
chmod +x "$fake"

printf '50\n' >"$tmp/floor-gb.txt"
export DF="$fake" FLOOR_FILE="$tmp/floor-gb.txt" DATA_MOUNT=/mnt/d ROOT_MOUNT=/

gb() { echo $(($1 * 1024 * 1024)); }

fail=0
expect() { # name, expected exit, command...
  local name=$1 want=$2
  shift 2
  "$@" >"$tmp/out" 2>&1
  local got=$?
  if [ "$got" -ne "$want" ]; then
    echo "FAIL $name: exit $got, want $want"
    sed 's/^/  /' "$tmp/out"
    fail=1
  else
    echo "ok   $name"
  fi
}

FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "both fine" 0 bash "$script" check
FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 49) expect "/mnt/d under floor" 1 bash "$script" check
FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 50) expect "/mnt/d at floor" 0 bash "$script" check
FAKE_ROOT_KB=$(gb 4) FAKE_DATA_KB=$(gb 1500) expect "/ under 5 GB" 1 bash "$script" check
FAKE_ROOT_KB=$(gb 5) FAKE_DATA_KB=$(gb 1500) expect "/ at 5 GB" 0 bash "$script" check

# after: / used by the build is printed; / dropping under 5 GB fails.
FAKE_ROOT_KB=$(gb 28) FAKE_DATA_KB=$(gb 1500) expect "after reports use" 0 bash "$script" after "$(gb 29)"
grep -q 'root_used_mb=1024' "$tmp/out" || { echo "FAIL after: no root_used_mb=1024"; sed 's/^/  /' "$tmp/out"; fail=1; }
FAKE_ROOT_KB=$(gb 4) FAKE_DATA_KB=$(gb 1500) expect "after / under 5 GB" 1 bash "$script" after "$(gb 29)"

# No args means check (T-4328 runs it bare).
FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "no args, fine" 0 bash "$script"
FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 49) expect "no args, /mnt/d under floor" 1 bash "$script"

# Fail closed: a missing or bad df result for either disk, or /mnt/d not mounted, exits 1.
for mode in data-missing root-missing data-unmounted data-garbage; do
  FAKE_MODE=$mode FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "fail closed: $mode" 1 bash "$script" check
  FAKE_MODE=$mode FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "fail closed (no args): $mode" 1 bash "$script"
done
FAKE_MODE=data-missing FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "after, missing row" 1 bash "$script" after "$(gb 29)"

# Bad input exits 2, not 0.
FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "unknown mode" 2 bash "$script" nope
FLOOR_FILE="$tmp/missing" FAKE_ROOT_KB=$(gb 29) FAKE_DATA_KB=$(gb 1500) expect "missing floor file" 2 bash "$script" check

[ "$fail" -eq 0 ] && echo tests_done
exit "$fail"
