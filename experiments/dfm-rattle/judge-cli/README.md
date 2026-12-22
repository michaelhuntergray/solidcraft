# DFM line verdicts and part status

From `experiments/dfm-rattle`, run `bash judge-cli/check.sh`. Set `BUILD_WRAPPER` to the command that must precede each Bazel build. The check builds the library and executable with one job, runs the shared vectors and report tests, then requires two specific theorem failures in temporary copies.

## One verdict per line

```sh
printf '0 1500 1500 - 1\n1 1 3 334 - 0\n2 2 3\nbad\n' | bazel-bin/judge-cli/cli lines
```

The program writes `Pass`, `Warn`, `Fail` and `NotChecked` on separate lines for this example. A completed batch exits 0. Standard error carries the notice `verdict proved, measurement not proved` in both modes.

Use ASCII decimal u32 fields with one space between fields. End each line with LF. The last LF is optional. An empty file gives no verdicts. A blank line, invalid byte, overflow, extra field or other parse error gives one `NotChecked` at that position.

| Input | Meaning |
| --- | --- |
| `0 measured min max binding` | Direct comparison in the same units, such as micrometers or millidegrees |
| `1 part whole min max binding` | Compare the ratio with limits in permille |
| `2 a b` | Worse of two outcomes. Codes 0, 1, 2 and 3 mean Pass, Warn, Fail and NotChecked respectively |

Use `-` for an absent measurement, part, whole or bound. Use 1 for a binding limit and 0 for a warning. The vector test translates each B1 JSON object to this format and uses only its `expect` field for the expected output.

## One status per part

```sh
bazel-bin/judge-cli/cli report injection hdpe REQUIRED PART
```

The caller supplies the required list from the process and material profile. This pilot accepts only `injection hdpe`. REQUIRED contains one decimal u32 check ID per line. PART contains an ID, one space and a line from the table, or the literal `na` for a feature count of zero. For example, `8 0 1500 1500 - 1` passes check 8 and `9 na` marks check 9 as NotApplicable.

The first output line gives the status. The following lines give each distinct ID and its worst result or `missing`. A judged result takes priority over `na`. Usage errors include wrong arguments, unreadable files and invalid file IDs. A bad measurement payload gives NotChecked.

| First matching condition | Status | Exit |
| --- | --- | --- |
| Usage error | USAGE on standard error | 2 |
| Any failure, even with missing checks | FAILED | 1 |
| Empty required list, empty results or missing required ID | NOT CHECKED | 3 |
| Any NotChecked, or all required checks NotApplicable | NOT CHECKED | 3 |
| Otherwise | OK | 0 |

## Proof boundary

The `b3` library proves totality and exact results. P2 maps the B1 specifications over the parsed lines and proves the output length separately. P3 uses the complete result list for failures and unchecked results. It tests coverage and applicability only for required IDs. The lookup proof folds duplicates with B1's severity order.

The separate `cli` executable uses the Rust dialect of Rattle. Bazel checks it, but there is no functional proof of argument handling, file selection, line splitting, printing or exit-code conversion. The tests cover those operations. No proof checks the profile source, measured values or feature counts.
