# T-4347 Rust half: measurements

rustc 1.99.1 (58cf8f9c3 2026-10-13), 16 CPUs, shared lab host. Run all commands in `experiments/dfm-rust`.

Other builds ran at the same time. The load value is the 1-minute load average from `uptime` at the run.
These runs did not hold the shared build lock.

| Item | Command | Runs | Value | Load |
|---|---|---|---|---|
| Release build, cold | `rm -rf target`, then `bash -c 'TIMEFORMAT=%R; time nice cargo build --release'` | 5 | median 0.136 s (0.124, 0.130, 0.136, 0.143, 0.155) | 18.45 |
| Test, warm | `nice cargo test` once, then 5 x `bash -c 'TIMEFORMAT=%R; time nice cargo test'` | 5 | median 0.085 s (0.074, 0.078, 0.085, 0.087, 0.094) | 18.45 |
| Release rlib size | `nice cargo build --release && stat -c %s target/release/libdfm_rust.rlib` | 1 | 13344 bytes | not measured |
| Vector binary size, stripped | `CARGO_PROFILE_RELEASE_STRIP=symbols nice cargo build --release --example vectors && stat -c %s target/release/examples/vectors` | 1 | 347608 bytes | not measured |
| Source lines, `src/lib.rs` | `wc -l src/lib.rs` | 1 | 45 | not applicable |
| Test lines | `wc -l tests/vectors.rs tests/common/mod.rs` | 1 | 70 | not applicable |
| Crate dependencies | `grep -A1 '^\[dependencies\]' Cargo.toml` | 1 | 0 | not applicable |

## Vector binary

`examples/vectors.rs` prints one line for each vector and exits 0 only if all match, like the Rattle
vector binary. It is dynamically linked. One difference: it holds the JSON text and parses it at run time.
The Rattle binary holds a generated table. The size includes that parser and text.

## Gaps

- No `serde_json`: a new dependency needs a stop-and-report, so the code parses the flat JSON lines by hand.
