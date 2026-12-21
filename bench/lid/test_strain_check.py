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

    def _run_params(self, mutate, text=None):
        params = json.loads((HERE / "params.json").read_text(encoding="utf-8"))
        mutate(params)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "p.json"
            path.write_text(text(params) if text else json.dumps(params), encoding="utf-8")
            return run(path)

    def test_bad_snap_dimensions_exit_2(self):
        for key, value in (
            ("length_mm", 0), ("length_mm", -14.0), ("length_mm", 1e-200),
            ("root_thickness_mm", 0), ("root_thickness_mm", -1.6),
            ("undercut_mm", 0), ("undercut_mm", -1.2),
        ):
            with self.subTest(key=key, value=value):
                res = self._run_params(lambda p: p["snaps"][0].update({key: value}))
                self.assertEqual(res.returncode, 2, res.stdout + res.stderr)

    def test_non_finite_dimensions_exit_2(self):
        for token in ("NaN", "Infinity"):
            with self.subTest(token=token):
                res = self._run_params(
                    lambda p: p["snaps"][0].update({"length_mm": 14.0}),
                    text=lambda p: json.dumps(p).replace('"length_mm": 14.0', f'"length_mm": {token}', 1),
                )
                self.assertEqual(res.returncode, 2, res.stdout + res.stderr)

    def test_permissible_strain_mismatch_exits_2(self):
        res = self._run_params(lambda p: p["material"].update({"permissible_strain_pct": 6.0}))
        self.assertEqual(res.returncode, 2, res.stdout + res.stderr)
        self.assertIn("repeat_factor", res.stderr)

    def test_outer_dim_over_max_exits_2(self):
        res = self._run_params(lambda p: p["lid"].update({"outer_length_mm": 300.0}))
        self.assertEqual(res.returncode, 2, res.stdout + res.stderr)
        self.assertIn("max_outer_mm", res.stderr)


if __name__ == "__main__":
    unittest.main()
