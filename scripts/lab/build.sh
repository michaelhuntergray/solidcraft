#!/usr/bin/env bash
# Lab build: `cargo build --locked --release -p solidcraft-cli` with every large write on /mnt/d.
# Clone, CARGO_HOME, CARGO_TARGET_DIR and TMPDIR live under /mnt/d/cad. The pinned toolchain is
# read from ~/.rustup (nothing is installed or changed there). Needs Rust 1.95 or newer.
# Exit 0 built; 1 disk too small, old Rust, or build failed; 2 bad setup.
# Test/override hooks: LAB_BASE, TOOLCHAIN_BIN.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
base=${LAB_BASE:-/mnt/d/cad}
toolchain_bin=${TOOLCHAIN_BIN:-$HOME/.rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/bin}
min_major=1
min_minor=95

case "$repo" in
"$base"/*) ;;
*)
  echo "STOP: clone $repo is not under $base" >&2
  exit 2
  ;;
esac

if [ ! -x "$toolchain_bin/cargo" ] || [ ! -x "$toolchain_bin/rustc" ]; then
  echo "STOP: pinned toolchain missing at $toolchain_bin" >&2
  exit 2
fi

export PATH="$toolchain_bin:$PATH"
export RUSTC="$toolchain_bin/rustc"
export CARGO_HOME="$base/cargo"
export CARGO_TARGET_DIR="$base/target"
export TMPDIR="$base/tmp/build"
export CARGO_BUILD_JOBS=6
mkdir -p "$CARGO_HOME" "$CARGO_TARGET_DIR" "$TMPDIR"

rust_version=$(rustc --version | awk '{print $2}')
major=${rust_version%%.*}
rest=${rust_version#*.}
minor=${rest%%.*}
echo "rustc=$rust_version"
if [ "$major" -lt "$min_major" ] || { [ "$major" -eq "$min_major" ] && [ "$minor" -lt "$min_minor" ]; }; then
  echo "STOP: Rust $rust_version is older than $min_major.$min_minor" >&2
  exit 1
fi

# Disk check before; keep the free KB on / to measure the build's use.
before=$(bash "$here/disk-check.sh" check) || {
  echo "$before"
  exit 1
}
echo "$before"
root_before_kb=$(printf '%s\n' "$before" | awk -F= '$1=="root_free_kb" {print $2}')

cd "$repo" || exit 2
start=$(date +%s)
cargo build --locked --release -p solidcraft-cli </dev/null
build_status=$?
elapsed=$(($(date +%s) - start))

after=$(bash "$here/disk-check.sh" after "$root_before_kb")
after_status=$?
echo "$after"
echo "build_seconds=$elapsed"
if [ "$build_status" -ne 0 ]; then
  echo "STOP: cargo build failed ($build_status)" >&2
  exit 1
fi

bin="$CARGO_TARGET_DIR/release/solidcraft-cli"
if [ ! -x "$bin" ]; then
  echo "STOP: binary missing: $bin" >&2
  exit 1
fi
echo "binary_bytes=$(stat -c %s "$bin")"
echo "target_gb=$(du -sk "$CARGO_TARGET_DIR" | awk '{print int(($1 + 1048575) / 1048576)}')"
echo "cargo_home_mb=$(du -sk "$CARGO_HOME" | awk '{print int($1 / 1024)}')"

# Version: the CLI's --version, else the workspace version in Cargo.toml.
if version=$("$bin" --version </dev/null 2>/dev/null) && [ -n "$version" ]; then
  version=$(printf '%s\n' "$version" | head -n 1)
else
  version="Cargo.toml $(awk -F'"' '/^version *=/ {print $2; exit}' Cargo.toml)"
fi
echo "version=$version"

exit "$after_status"
