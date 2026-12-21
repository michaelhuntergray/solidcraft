"""Tests for strain_check.py. Run: python3 -m unittest discover bench/lid"""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPT = HERE / "strain_check.py"


def run(path):
    return subprocess.run(
        [sys.executable, "-I", str(SCRIPT), str(path)],
        capture_output=True, text=True, check=False,
    )


class StrainCheck(unittest.TestCase):
    def test_design_params_pass(self):
        res = run(HERE / "params.json")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        # 1.5 * 1.6 * 1.2 / 14^2 = 1.47 %
        self.assertIn("strain=1.47 %", res.stdout)
        self.assertIn("result: pass", res.stdout)

    def test_short_thick_snap_fails(self):
        res = run(HERE / "fixtures" / "fail.json")
        self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
        # 1.5 * 2.0 * 1.5 / 6^2 = 12.50 %
        self.assertIn("[fail] S2 strain=12.50 %", res.stdout)
        self.assertIn("[pass] S1", res.stdout)

    def test_malformed_input_exits_2(self):
        with tempfile.TemporaryDirectory() as tmp:
            bad = Path(tmp) / "bad.json"
            bad.write_text(json.dumps({"material": {}, "snaps": []}), encoding="utf-8")
            self.assertEqual(run(bad).returncode, 2)


if __name__ == "__main__":
    unittest.main()
