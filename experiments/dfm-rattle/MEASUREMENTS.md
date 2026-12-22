# DFM Rattle measurements

The five checks occupy 75 source lines in `dfm/src/lib.rt` and one proof line in
`dfm/proofs/Lib.antt` (`wc -l dfm/src/lib.rt dfm/proofs/Lib.antt`). The proof line
selects Rattle's `auto` tactic for all open goals.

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

Binary size and vector result: pending the expanded shared vector file.
