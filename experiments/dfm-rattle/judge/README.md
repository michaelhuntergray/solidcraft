# Proved DFM verdict core

`tests/vectors.jsonl` is the shared input for the Rattle runner and the later Rust twin and line program. Each line is one JSON object and ends with a newline. All numbers are nonnegative `u32` integers; absent measurements and bounds are JSON `null`; `binding` is a JSON boolean. Each row has `expect` (`Pass`, `Warn`, `Fail`, or `NotChecked`).

`op: "judge"` uses `measured` and `limit: {min, max, binding}`. `op: "judge_ratio"` uses `part`, `whole`, and the same limit shape in permille. `op: "worst"` uses `a` and `b` outcome names. The file has 76 rows: 28 direct judgments, 32 ratios, and all 16 ordered outcome pairs. `gen_vectors.py` refuses a missing final newline or a changed row count.

Run `python3 judge/gen_vectors.py --check` from the Bazel module before the build. `check.sh` runs the proved library, checks forbidden proof bypasses, runs all vectors, and checks that a planted boundary fault fails in the theorem step.
