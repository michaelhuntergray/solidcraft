# DFM Rattle measurements

The five checks occupy 75 source lines in `dfm/src/lib.rt` and one proof line in
`dfm/proofs/Lib.antt`. The vector runner has 34 source lines in
`vectors/src/main.rt` and 49 generated source lines in `vectors/src/table.rt`.
Command: `wc -l dfm/src/lib.rt dfm/proofs/Lib.antt vectors/src/main.rt
vectors/src/table.rt`. The proof line selects Rattle's `auto` tactic for all
open goals.

The clean proved library build took **341.319 s** with an initially empty Bazel
output root on the nvme disk. Command:

```sh
flock ~/pilot-rattle/heavy.lock nice bazel build --jobs=2 //dfm:dfm
```

The 16 `RattleTheorem` actions spanned **249.187 s** in that build. The sum of
their individual durations was 288.714 s because some actions ran in parallel.
I measured this from Bazel's `command.profile.gz` trace by taking the last
theorem action end time minus the first theorem action start time. The DFM
library's own theorem action took 1.462 s. The build exited 0 with no unproved
rule or new axiom.

The proved vector binary build ran `heavy.sh bazel build --jobs=1 //vectors:vectors`
and exited 0 in 43.433 s after 53 cached actions. The resulting
`bazel-bin/vectors/vectors` is **115,776 bytes** (`stat -c %s`).

`heavy.sh ./bazel-bin/vectors/vectors` exited 0: all 39 shared vectors passed.
For the negative check, I changed only the expected verdict of the 1499 µm
wall row to `pass`, regenerated `table.rt`, and built the binary again. The same
run command exited 1 and printed `FAIL` for that row. I then copied the
committed Rust vector file back and regenerated the table; all three JSONL
copies again have SHA-256
`a6e8647313b28fbbf648508ae567b6e183f02bd0cc500f1b3a6da82036e160cf`.
After restoration, `heavy.sh bazel build --jobs=1 //vectors:vectors`
exited 0 in 7.377 s, and the binary run exited 0 with all 39 rows passing.
