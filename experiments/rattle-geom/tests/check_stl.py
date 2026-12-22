#!/usr/bin/env python3
"""Independent check of an STL file of the tapered box. Uses trimesh, not our code.

usage: check_stl.py FILE WIDTH DEPTH HEIGHT INSET     (whole micrometers)
Exit 0: the mesh is watertight and winding consistent, has 8 vertices and 12 faces, and its bounds and
signed volume match the hand formulas. Else exit 1.
"""
import math
import sys
from fractions import Fraction

import trimesh


def main() -> int:
    path = sys.argv[1]
    w, d, h, i = (int(a) for a in sys.argv[2:6])

    # Hand formulas. The box starts at the origin; the top is smaller by i on each side.
    want_bounds = [[0, 0, 0], [w, d, h]]
    bottom = w * d
    middle = Fraction((w - i) * (d - i))
    top = (w - 2 * i) * (d - 2 * i)
    want_volume = Fraction(h, 6) * (bottom + 4 * middle + top)

    mesh = trimesh.load(path, file_type="stl", force="mesh")
    bad = []
    if not mesh.is_watertight:
        bad.append("not watertight")
    if not mesh.is_winding_consistent:
        bad.append("winding not consistent")
    if len(mesh.vertices) != 8 or len(mesh.faces) != 12:
        bad.append(f"{len(mesh.vertices)} vertices, {len(mesh.faces)} faces, want 8 and 12")
    if mesh.bounds.tolist() != want_bounds:
        bad.append(f"bounds {mesh.bounds.tolist()}, want {want_bounds}")
    # The signed volume, within a relative tolerance of 1e-9.
    if not math.isclose(mesh.volume, float(want_volume), rel_tol=1e-9):
        bad.append(f"volume {mesh.volume}, want {float(want_volume)}")

    for line in bad:
        print(f"FAIL {path}: {line}")
    if not bad:
        print(f"ok   {path}: watertight, bounds {want_bounds}, volume {float(want_volume)}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
