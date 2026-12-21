# T-4347 Rust half: measurements

| Item | Value |
|---|---|
| Source lines (`src/lib.rs`, after `cargo fmt`) | 45 |
| Test lines (`tests/vectors.rs`) | 47 |
| `cargo build --release`, cold (`target/` removed) | 0.09 s (rustc 1.99.1, no dependencies) |
| Release rlib size | 12730 bytes |
| `cargo test`, warm build | 1 integration test, 19 vectors, all pass; test run under 0.01 s |
| `cargo clippy --all-targets -- -D warnings` | clean |
| Crate dependencies | 0 |

## Gaps

- No `serde_json`: a new dependency needs a stop-and-report, so the test parses the flat JSON lines by hand. It handles only this flat shape.
- Multiplications use `checked_mul`; overflow gives Fail. The spec does not state overflow behavior.
- `cargo test` wall time was not timed with a separate tool; `time` output showed no figure above noise.
- Types are `i64`; the brief gave no width.
