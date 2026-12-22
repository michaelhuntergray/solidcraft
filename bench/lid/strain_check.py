#!/usr/bin/env python3
"""Strain check for the snap-fit lid cantilevers (T-4349).

Reads params.json, computes root strain per snap with the constant-section
cantilever formula eps = 1.5 * h * y / L^2, prints one line per snap and exits
0 when every snap is at or under the permissible strain, 1 when any snap is
over it, and 2 when the input is missing or malformed.

Usage: python3 strain_check.py [params.json]
"""
import json
import math
import sys
from pathlib import Path


def root_strain(h, y, length):
    """Outer-fibre strain at the root of a constant-section cantilever (fraction)."""
    return 1.5 * h * y / (length * length)


def _positive(snap, key):
    value = snap.get(key)
    if not isinstance(value, (int, float)) or isinstance(value, bool):
        raise ValueError(f"snap {snap.get('id', '?')}: {key} is not a number")
    if not math.isfinite(value) or value <= 0:
        raise ValueError(f"snap {snap.get('id', '?')}: {key} must be > 0")
    return float(value)


def check(params):
    """Return (lines, ok). Raises ValueError on malformed params."""
    material = params.get("material")
    if not isinstance(material, dict):
        raise ValueError("material missing")
    limit_pct = _positive(material, "permissible_strain_pct")
    if "yield_strain_pct" in material or "repeat_factor" in material:
        yield_pct = _positive(material, "yield_strain_pct")
        factor = _positive(material, "repeat_factor")
        if abs(limit_pct - factor * yield_pct) > 1e-6:
            raise ValueError(
                f"material: permissible_strain_pct {limit_pct} != "
                f"repeat_factor {factor} * yield_strain_pct {yield_pct}"
            )
    lid = params.get("lid")
    if lid is not None:
        if not isinstance(lid, dict):
            raise ValueError("lid is not an object")
        if "max_outer_mm" in lid:
            max_outer = _positive(lid, "max_outer_mm")
            for key in ("outer_length_mm", "outer_width_mm", "outer_height_mm"):
                if key in lid and _positive(lid, key) > max_outer:
                    raise ValueError(f"lid: {key} {lid[key]} exceeds max_outer_mm {max_outer}")
    snaps = params.get("snaps")
    if not isinstance(snaps, list) or not snaps:
        raise ValueError("snaps missing or empty")

    lines = []
    ok = True
    for snap in snaps:
        if not isinstance(snap, dict):
            raise ValueError("snap entry is not an object")
        length = _positive(snap, "length_mm")
        h = _positive(snap, "root_thickness_mm")
        y = _positive(snap, "undercut_mm")
        if length * length == 0 or not math.isfinite(length * length):
            raise ValueError(f"snap {snap.get('id', '?')}: length_mm squared is not usable")
        eps_pct = root_strain(h, y, length) * 100.0
        if not math.isfinite(eps_pct):
            raise ValueError(f"snap {snap.get('id', '?')}: strain is not finite")
        status = "pass" if eps_pct <= limit_pct else "fail"
        ok = ok and status == "pass"
        lines.append(
            f"[{status}] {snap.get('id', '?')} strain={eps_pct:.2f} % "
            f"limit={limit_pct:.2f} % (L={length} mm h={h} mm y={y} mm)"
        )
    return lines, ok


def main(argv):
    path = Path(argv[1]) if len(argv) > 1 else Path(__file__).with_name("params.json")
    try:
        params = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(params, dict):
            raise ValueError("top level is not an object")
        lines, ok = check(params)
    except (OSError, ValueError) as err:
        print(f"error: {path}: {err}", file=sys.stderr)
        return 2
    for line in lines:
        print(line)
    print("result: " + ("pass" if ok else "fail"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
