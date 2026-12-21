#!/usr/bin/env bash
# Lab disk guard. Two disks: / (small, must keep 5 GB free) and /mnt/d (build disk, floor from
# scripts/lab/floor-gb.txt, first value).
#   disk-check.sh [check]          (default with no args) exit 1 if /mnt/d is under the floor or / is under 5 GB free
#   disk-check.sh after <root_kb>  same checks, and print how much the build used on /
#                                  (<root_kb> is the free space on / before the build, in KB)
# Prints key=value lines. Exit 0 ok, 1 disk too small, 2 bad input.
# Test hooks: DF (df command), FLOOR_FILE, DATA_MOUNT, ROOT_MOUNT.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
df_cmd=${DF:-df}
floor_file=${FLOOR_FILE:-$here/floor-gb.txt}
data_mount=${DATA_MOUNT:-/mnt/d}
root_mount=${ROOT_MOUNT:-/}
root_min_gb=5

mode=${1:-check}
case "$mode" in
check | after) ;;
*)
  echo "usage: disk-check.sh [check] | after <root_free_kb_before>" >&2
  exit 2
  ;;
esac

# free_kb <mount>: prints the free KB of that mount. Fails (nonzero, no output) when df gives no
# row, a free value that is not a whole number, or a row for another mount (so an unmounted
# /mnt/d, which df reports as part of /, fails closed).
free_kb() {
  local row kb on
  row=$("$df_cmd" -Pk "$1" 2>/dev/null | awk 'NR==2 {print $4, $6}') || return 1
  kb=${row%% *}
  on=${row#* }
  case "$kb" in '' | *[!0-9]*) return 1 ;; esac
  [ "$on" = "$1" ] || return 1
  printf '%s\n' "$kb"
}

if [ ! -r "$floor_file" ]; then
  echo "disk-check: cannot read floor file $floor_file" >&2
  exit 2
fi
floor_gb=$(awk 'NR==1 {print $1; exit}' "$floor_file")
case "$floor_gb" in
'' | *[!0-9]*)
  echo "disk-check: floor is not a whole number of GB: '$floor_gb'" >&2
  exit 2
  ;;
esac

bad=0
root_kb=$(free_kb "$root_mount") || {
  echo "STOP: no valid df result for $root_mount" >&2
  bad=1
}
data_kb=$(free_kb "$data_mount") || {
  echo "STOP: no valid df result for $data_mount (missing or not mounted)" >&2
  bad=1
}
[ "$bad" -eq 0 ] || exit 1

gb_kb=$((1024 * 1024))
echo "root_free_kb=$root_kb"
echo "root_free_gb=$((root_kb / gb_kb))"
echo "data_free_gb=$((data_kb / gb_kb))"
echo "data_floor_gb=$floor_gb"

status=0
if [ "$root_kb" -lt $((root_min_gb * gb_kb)) ]; then
  echo "STOP: $root_mount has under ${root_min_gb} GB free" >&2
  status=1
fi
if [ "$data_kb" -lt $((floor_gb * gb_kb)) ]; then
  echo "STOP: $data_mount has under ${floor_gb} GB free" >&2
  status=1
fi

if [ "$mode" = after ]; then
  before_kb=${2:-}
  case "$before_kb" in
  '' | *[!0-9]*)
    echo "disk-check: after needs the free KB on / from before the build" >&2
    exit 2
    ;;
  esac
  echo "root_used_mb=$(((before_kb - root_kb) / 1024))"
fi

exit "$status"
