#!/usr/bin/env python3
"""Independent check of an STL file of the open shell. Uses trimesh, not our code.

usage: check_shell.py FILE WIDTH DEPTH HEIGHT WALL FLOOR     (whole micrometers)
Exit 0: the mesh is watertight and winding consistent, has 16 vertices and 28 faces, is one body, and
its bounds and signed volume match the hand formulas. Else exit 1.
"""
import math
import sys

import trimesh


def main() -> int:
    path = sys.argv[1]
    w, d, h, t, f = (int(a) for a in sys.argv[2:7])

    # Hand formulas. The outer box starts at the origin. The cavity is open at the top: it is t
    # inside each wall and starts at z = f.
    want_bounds = [[0, 0, 0], [w, d, h]]
    want_volume = w * d * h - (w - 2 * t) * (d - 2 * t) * (h - f)

    mesh = trimesh.load(path, file_type="stl", force="mesh")
    bad = []
    if not mesh.is_watertight:
        bad.append("not watertight")
    if not mesh.is_winding_consistent:
        bad.append("winding not consistent")
    if len(mesh.vertices) != 16 or len(mesh.faces) != 28:
        bad.append(f"{len(mesh.vertices)} vertices, {len(mesh.faces)} faces, want 16 and 28")
    if mesh.body_count != 1:
        bad.append(f"{mesh.body_count} bodies, want 1")
    if mesh.bounds.tolist() != want_bounds:
        bad.append(f"bounds {mesh.bounds.tolist()}, want {want_bounds}")
    # The signed volume, within a relative tolerance of 1e-9.
    if not math.isclose(mesh.volume, want_volume, rel_tol=1e-9):
        bad.append(f"volume {mesh.volume}, want {want_volume}")

    for line in bad:
        print(f"FAIL {path}: {line}")
    if not bad:
        print(f"ok   {path}: watertight, bounds {want_bounds}, volume {want_volume}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
