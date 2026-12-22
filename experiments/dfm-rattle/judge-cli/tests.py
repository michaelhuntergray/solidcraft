"""Black-box tests for the integer line protocol and P3 process status."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
CLI = ROOT / "bazel-bin/judge-cli/cli"
NOTICE = "verdict proved, measurement not proved"
NAMES = ["Pass", "Warn", "Fail", "NotChecked"]
PASS = "0 10 10 - 1"
WARN = "0 9 10 - 0"
FAIL = "0 9 10 - 1"


def encode(row):
    if row["op"] == "worst":
        return f"2 {NAMES.index(row['a'])} {NAMES.index(row['b'])}"
    limit = row["limit"]
    values = ([0, row["measured"]] if row["op"] == "judge"
              else [1, row["part"], row["whole"]])
    values.extend([limit["min"], limit["max"], int(limit["binding"])])
    return " ".join("-" if x is None else str(x) for x in values)


class Program(unittest.TestCase):
    def invoke(self, code, *args, data=b""):
        p = subprocess.run([CLI, *args], input=data, capture_output=True, timeout=10)
        self.assertEqual(p.returncode, code, p.stderr)
        self.assertIn(NOTICE, p.stderr.decode().splitlines())
        return p.stdout.decode().splitlines()

    def test_vectors(self):
        rows = [json.loads(x) for x in (ROOT / "judge/tests/vectors.jsonl").read_text().splitlines()]
        self.assertTrue(rows)
        data = "".join(encode(row) + "\n" for row in rows).encode()
        self.assertEqual(self.invoke(0, "lines", data=data), [r["expect"] for r in rows])

    def test_parse_errors_keep_position_and_count(self):
        bad = [b"", b"\xff", b"2 1", b"2 4 0", b"2 0 4", b"9 0 0", b"2 0 0 0",
               b"0 4294967296 0 - 1", b"0 1 - x 0", b"0 1 0 - 2", b"0 1 0 - 1 ",
               b"0 -1 0 - 1", b"0 1 0  1", b"0 1 0 -- 1", b"1 1 2 0 - 0!"]
        data = b"\n".join([PASS.encode(), *bad, WARN.encode()])
        self.assertEqual(self.invoke(0, "lines", data=data),
                         ["Pass"] + ["NotChecked"] * len(bad) + ["Warn"])
        self.assertEqual(self.invoke(0, "lines"), [])

    def report(self, code, required, results):
        with tempfile.TemporaryDirectory() as tmp:
            profile, part = Path(tmp) / "required", Path(tmp) / "part"
            profile.write_text("".join(f"{i}\n" for i in required))
            part.write_text("".join(f"{i} {x}\n" for i, x in results))
            output = self.invoke(code, "report", "injection", "hdpe", profile, part)
            self.assertEqual(output[0], {0: "OK", 1: "FAILED", 3: "NOT CHECKED"}[code])
            return output[1:]

    def test_1_usage(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "input"
            missing = Path(tmp) / "absent"
            path.write_text("1\n")
            self.invoke(2)
            self.invoke(2, "lines", "extra")
            self.invoke(2, "report", "unknown", "hdpe", path, path)
            self.invoke(2, "report", "injection", "unknown", path, path)
            self.invoke(2, "report", "injection", "hdpe", missing, path)
            self.invoke(2, "report", "injection", "hdpe", path, missing)
            path.write_text("bad id\n")
            self.invoke(2, "report", "injection", "hdpe", path, path)

    def test_2_failure_wins(self):
        out = self.report(1, [1, 2, 3], [(1, FAIL), (1, PASS), (2, "bad")])
        self.assertIn("2 NotChecked", out)
        self.assertIn("3 missing", out)
        self.report(1, [], [(4, FAIL)])

    def test_3_empty_required(self):
        self.report(3, [], [(1, PASS)])

    def test_4_empty_results(self):
        self.report(3, [1], [])

    def test_4_remove_required_result(self):
        part = [(1, PASS), (2, PASS)]
        self.report(0, [1, 2], part)
        self.report(3, [1, 2], part[:-1])

    def test_5_unchecked(self):
        self.report(3, [1], [(1, PASS), (7, "bad")])
        self.report(3, [1], [(1, "bad"), (1, WARN)])

    def test_6_no_required_feature(self):
        self.report(3, [1, 2], [(1, "na"), (2, "na"), (9, PASS)])

    def test_7_ok_with_warnings(self):
        out = self.report(0, [1, 2], [(1, WARN), (1, PASS), (2, "na"), (3, WARN)])
        self.assertIn("1 Warn", out)
        self.assertIn("3 Warn", out)
        self.report(0, [1], [(1, "na"), (1, PASS)])


if __name__ == "__main__":
    unittest.main()
