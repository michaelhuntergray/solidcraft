# Snap-fit enclosure lid (HDPE, injection molded)

Ticket T-4349, issue #9, Milestone 1. Parameters: `bench/lid/params.json`. Check: `python3 bench/lid/strain_check.py` (exit 0 pass, 1 fail, 2 bad input). Tests: `python3 -m unittest discover -s bench/lid`.

## Part

| Item | Value | Status |
|---|---|---|
| Outer size | 200 x 150 x 20 mm; largest side 200 mm, at or under 250 mm (R2) | verified: params.json |
| Wall | 2.0 mm, uniform | assumed: design choice; check against the HDPE wall row in `bench/dfm` when T-4346 lands |
| Draft | 1.0 deg on all walls normal to the parting plane | assumed: design choice; check against the HDPE draft row when T-4346 lands |
| Inner corner radius | 1.0 mm (0.5 x wall) | assumed |
| Snaps | 4 cantilever hooks, one at the middle of each side | design choice |

## Snap geometry (each of 4)

| Item | Symbol | Value |
|---|---|---|
| Beam length | L | 14.0 mm |
| Root thickness, constant section | h | 1.6 mm (0.8 x wall, keeps the root thinner than the wall to limit sink) |
| Beam width | b | 8.0 mm |
| Undercut = deflection | y | 1.2 mm |
| Entry angle | alpha | 30 deg |
| Return angle | alpha' | 45 deg (the lid can be removed) |
| Root radius | r | 0.8 mm (r/h = 0.5; guide minimum 0.015 in = 0.38 mm) [1] |

## Strain

Constant-section rectangular cantilever, tensile side on the small face b (Table 1, design 1 [1]):

eps = 1.5 x h x y / L^2 = 1.5 x 1.6 x 1.2 / 14^2 = 0.0147 = **1.47 %**

| Item | Value | Source | Status |
|---|---|---|---|
| HDPE yield strain | 9.0 % (ISO 527, 23 C, 50 mm/min, Epsotech PE-HA1-NC) | [2] | one source: confidence low |
| Single-join limit | partially crystalline material may be strained almost to yield in one brief snap | [1] p.11 | method |
| Repeat factor | 0.6 for frequent separation and rejoining | [1] Table 2 | method |
| **Permissible strain (provisional)** | 0.6 x 9.0 % = **5.4 %** | [1], [2] | provisional |
| Computed root strain | 1.47 % | strain_check.py | pass, margin 3.7x |

Assumption: Bayer Table 2 [1] lists no PE row. The single-join limit is taken as the full yield strain ("almost to the yield point", [1] p.11) and the repeat factor as 0.6; the 3.7x margin absorbs this. Source [2] (Knowde) is bot-blocked and was not opened, so the 9.0 % yield strain is unchecked and the limit stays provisional.

The limit is **provisional**: it rests on one datasheet value for one grade. When T-4346 merges, replace `material.permissible_strain_pct` in `params.json` with the HDPE snap-fit strain row in `bench/dfm` and re-run the check. If that row is still one-source, the dfm-molding role reports it as a warning, not a pass.

## Forces (per hook, for information; not checked by the script)

Secant modulus Es = 950 MPa (tensile modulus from [2]; assumed equal to the secant modulus at 1.5 %). Friction mu = 0.25 x 2.0 = 0.5 (PE rigid on steel, factor for same material) [1] Table 3.

| Item | Formula [1] | Value |
|---|---|---|
| Deflection force P | b h^2 Es eps / (6 L) | 3.4 N |
| Mating force W, alpha 30 deg | P (mu + tan alpha) / (1 - mu tan alpha) | 5.2 N per hook, about 21 N for the lid |
| Separation force, alpha' 45 deg | same, with alpha' | 10.2 N per hook, about 41 N for the lid |

## Fail case (test fixture)

`bench/lid/fixtures/fail.json`, snap S2: L = 6 mm, h = 2.0 mm, y = 1.5 mm gives eps = 12.5 %, over 5.4 %: exit 1.

## Sources

1. Bayer MaterialScience, *Snap-Fit Joints for Plastics: A Design Guide* (Table 1 equations, p.11 permissible strain, Table 2 repeat factor, Table 3 friction): https://fab.cba.mit.edu/classes/S62.12/people/vernelle.noel/Plastic_Snap_fit_design.pdf
2. Epsotech PE-HA1-NC HDPE technical data (elongation at yield 9.0 %, tensile modulus 950 MPa, ISO 527): https://www.knowde.com/stores/epsotech-germany/products/epsotech-pe-ha1-nc
3. BASF snap-fit design notes (classical beam formulas do not account for wall flex at the root, so they underestimate the beam's available deflection when L/h < 10; here L/h = 14/1.6 = 8.75): https://ulprospector.ul.com/1248/snapfit-3/

## Open questions

- The HDPE grade is not chosen. The yield strain varies by grade; the limit follows the chosen grade's datasheet.
- [2] was read from a search excerpt, not the full datasheet page, and the site is bot-blocked, so it is unchecked. Settle by opening the page by hand or by the T-4346 data row.
- Wall and draft values are not yet checked against sourced HDPE rules (T-4346).
- [3] says classical beam formulas ignore wall flex at the root and so underestimate the available deflection when L/h < 10 (this snap is 8.75). The formula is therefore conservative: real root strain is lower than computed. No correction factor is applied; the check errs safe.
