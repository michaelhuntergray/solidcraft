# T-4347 Rust half: measurements

rustc 1.99.1 (58cf8f9c3 2026-10-13), 16 CPUs, shared lab host, CARGO_BUILD_JOBS=1. Run all commands in `experiments/dfm-rust`.

All runs were in one `~/pilot-rattle/heavy.sh` entry (shared lock, 12 GB cap). Other processes ran on the host at the
same time. The load value is the 1-minute load average at the start of each run.

| Item | Command | Runs | Value | Load |
|---|---|---|---|---|
| Release build of the vector binary, cold | `rm -rf target`, then T with `CARGO_PROFILE_RELEASE_STRIP=symbols cargo build -q --release --example vectors` | 5 | median 0.379 s (0.397, 0.394, 0.352, 0.361, 0.379) | 4.35, 4.35, 4.35, 4.35, 4.35 |
| Test, warm | T with `cargo test -q`, after one untimed `cargo test -q` | 5 | median 0.056 s (0.055, 0.058, 0.055, 0.056, 0.057) | 4.40, 4.40, 4.40, 4.40, 4.40 |
| Release rlib size | `stat -c %s target/release/libdfm_rust.rlib` after an untimed `cargo build -q --release` | 1 | 13344 bytes | not applicable |
| Vector binary size, stripped | `stat -c %s target/release/examples/vectors` | 1 | 352184 bytes | not applicable |
| Source lines, `src/lib.rs` | `wc -l src/lib.rs` | 1 | 45 | not applicable |
| Test lines | `cat tests/vectors.rs tests/common/mod.rs \| wc -l` | 1 | 113 | not applicable |
| Crate dependencies | `grep -A1 '^\[dependencies\]' Cargo.toml` | 1 | 0 | not applicable |

## Timing and load commands

Bash. T and the load value were recorded as follows, with the load read just before each run:

```bash
TIMEFORMAT=%R
cut -d' ' -f1 /proc/loadavg                       # load
{ time <command> >/dev/null 2>&1; } 2>&1          # T, in seconds
```

## Vector binary

`examples/vectors.rs` prints one line for each vector and exits 0 only if all match, like the Rattle
vector binary. It is dynamically linked. One difference: it holds the JSON text and parses it at run time.
The Rattle binary holds a generated table. The size includes that parser and text.

## Gaps

- No `serde_json`: a new dependency needs a stop-and-report, so the code parses the flat JSON lines by hand.
