# Proved DFM verdict core

`tests/vectors.jsonl` is the shared input for the Rattle runner and the later Rust twin and line program. Each line is one JSON object and ends with a newline. All numbers are nonnegative `u32` integers; absent measurements and bounds are JSON `null`; `binding` is a JSON boolean. Each row has `expect` (`Pass`, `Warn`, `Fail`, or `NotChecked`).

`op: "judge"` uses `measured` and `limit: {min, max, binding}`. `op: "judge_ratio"` uses `part`, `whole`, and the same limit shape in permille. `op: "worst"` uses `a` and `b` outcome names. The file has 106 rows (42 direct judgments, 48 ratios, and all 16 ordered outcome pairs). The runner reports row numbers starting at zero.

From the Bazel module, run `python3 judge/gen_vectors.py` after editing vectors. The generator rejects a missing final newline or a changed row count. Run `bash judge/check.sh` to prove the library, scan for proof bypasses, check the generated table, run the vectors and test the proof against a temporary copy with faults at each bound of both comparisons. Set `BUILD_WRAPPER` to prefix each Bazel command if required.

The proof covers the verdict for the supplied integers. It does not verify how a part was measured.
