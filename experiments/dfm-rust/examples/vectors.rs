//! Runs the shared vectors, built into the binary, like the Rattle vector binary.
//! Prints one line per vector and exits 0 only if all match.

#[path = "../tests/common/mod.rs"]
mod common;

use std::process::ExitCode;

fn main() -> ExitCode {
    let data = include_str!("../../../tests/dfm-vectors/vectors.jsonl");
    let (mut count, mut all) = (0, true);
    for line in data.lines().filter(|l| !l.trim().is_empty()) {
        let (got, want) = common::verdicts(line);
        let ok = got == want;
        println!("{} {line}", if ok { "ok  " } else { "FAIL" });
        all &= ok;
        count += 1;
    }
    let summary = if all { "all pass" } else { "FAILURES" };
    println!("{count} vectors, {summary}");
    if all {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
