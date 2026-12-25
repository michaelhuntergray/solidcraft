# ftree: feature tree schema and container layout (Solidcraft fork)

Specs checked: the harness specs `cad-assistant.md` (Q3/Q12, Q13, Q8, Q10, section 6 crate interfaces; not reopened) and `rattle-solidcraft-findings.md`. Both live in the harness repo (`.agents/specs/`), not in this fork, so they are named, not linked. Fork facts are from a clone of `michaelhuntergray/solidcraft` (paths are repo-relative). Every claim is tagged **V** (verified: read in the code or a fetched doc) or **A** (assumed: the next step says what settles it). Out of scope: code, the container file extension (written `<ext>`).

## 1. Decision

`crates/ftree` defines a **neutral, narrow feature tree** (8 kinds) inside our **own zip container**. It **reuses** three things Solidcraft already owns:

| Need | Existing owner in the fork (reuse, do not rebuild) | Status |
| --- | --- | --- |
| Stable topological names | `crates/doc/src/persistent_name.rs`: `FaceName`/`EdgeName` grammar (`F2:top`, `F2:side:l4`, `F5:blend(<edge>)`, `F3:inner(<face>)`, `@F7.2`, `#[…]`), parse plus `Display`, bounded, never panics | V |
| Face picks (points) | `crates/doc/src/points.rs:44` `FacePick(pub Vec3)`: a **bare point** that picks a face (`document.rs` imports this one; `Draft`, `SnapFit`, `PartingDraft`, `Fillet.faces` hold it; command scripts take points only, `docs/scripts.md`, `crates/engine/src/frames.rs`). The `{pick, face}` struct in `joints.rs:105` is for joints only and is not used by features. | V |
| Face and edge names (look-up and verify) | `Feature.face_names` / `Feature.edge_names` (`document.rs`): persistent names stored beside the points of a feature. `doc::naming::face_names(&ModelBody)` lists a body's face names, `doc::naming::face_names_at(&ModelState, &[Vec3])` gives the name of the face holding each point (both `pub`) | V |
| Expressions with units | `crates/doc/src/expr.rs` `Expr` (text, kept as written; internal mm, rad, g; bare numbers take the param's unit; trig reads unitless as deg) | V |
| Rebuild path | command scripts `{"commands":[{"command","params"}]}` (`docs/scripts.md`), run by `solidcraft-cli run x.json --out x.step` and in-process by `Engine::run_script` (`crates/engine/src/lib.rs:8037`) | V |
| Zip and blob hashing conventions | `docs/design-container.md`: `container.json` format tag, `blobs/<sha256>.<ext>` hashed over exact uncompressed bytes, no ZIP64 or traversal, ≤10,000 entries | V |

**Rejected:**

| Alternative | Why not |
| --- | --- |
| Add our parts to Solidcraft's `.sc` container | Unknown extension parts trigger Solidcraft's newer-file compatibility handling (design-container.md, V); this would couple us to the upstream format (Q7). The `.sc` file rides **inside** our container instead (`native/`). |
| Use Solidcraft `document.json` as the tree | `FeatureKind` has well over 100 variants (sheet metal, frames, welds; V, document.rs). Every exporter would chase all of them. A narrow neutral set is exportable. |
| A new naming scheme | Duplicates `persistent_name.rs`. Its names are already in `F<n>:role` form, keyed on feature ids we control. |
| Names only, or points only | Names alone cannot be resolved in Fusion, FreeCAD or Onshape. Points alone fail after a parameter change. Hybrid below. |
| Constraint-driven sketches as the source of truth | Translating constraints between 5 solvers costs a lot and fails in many ways. Geometry with expression coordinates is authoritative; constraints are advisory. |

### API (the agreed crate interface, harness `cad-assistant.md` section 6)

```rust
pub struct Feature { pub id: FeatureId /* "F<n>" */, pub kind: Kind, pub params: Params, pub parent: Option<FeatureId> }
impl FeatureTree { pub fn rebuild(&self) -> Result<Model>; }
pub fn write(path: &Path, tree: &FeatureTree, step: &[u8], scripts: &Scripts) -> Result<()>;
pub fn read(path: &Path) -> Result<Container>;
```

`parent` = the feature whose result this feature edits (default: the previous feature in array order; a `sketch` has none unless it sits on a face of an earlier feature). Serialized as optional `parent` on each feature in `tree.json`. `params` here is the per-kind field set of section 2 (not the named parameters of section 3). The signatures are the interface only; field types are filled by FT-2 (A).

## 2. Feature types (Milestone 1 first)

Common fields on every feature: `id` (`"F<n>"`, never reused). Solidcraft's document `FeatureId` is a bare `u64` (`crates/doc/src/names.rs`, `#[serde(transparent)]`, V); the mapping is `"F<n>"` <-> `n` (the `F` prefix is the text form used in persistent names). Other common fields: `kind`, `name` (default: the `id`), `suppressed` (bool, default `false`), `parent` (optional, see API), `intent` (optional tag for `crates/dfm`: `wall`, `boss`, `rib`, `latch`, `plate`, `cosmetic`). Array order = timeline order. Every number field is an **expression string** (§3).

| kind | Fields | Solidcraft target command (V: `docs/features.md`) | M1 use |
| --- | --- | --- | --- |
| `sketch` | `plane` (`XY`, `XZ`, `YZ`, `{std, offset: expr}` or `{face: Ref, offset: expr}`); `entities[]`: `line{p0,p1}`, `arc{c,p0,p1,ccw}`, `circle{c,r}`, `point{p}` (coordinates are expr pairs); `constraints[]` advisory: `coincident`, `horizontal`, `vertical`, `distance`, `radius`, `equal`, `fixed`; `construction` flag per entity | `sketch.create` plus `sketch.*` entity commands | lid outline, boss circles, rib lines |
| `extrude` | `sketch` (id), `profiles` (`"all"` or indices), `op` (`new`, `join`, `cut`, `intersect`), `extent` (`{distance:e}`, `{symmetric:e}`, `{two_sides:[e,e]}`, `through_all`, `{to_face:Ref}`), `flip` (bool), `taper` (angle expr, optional) | `solid.extrude` | plate, bosses (`intent:boss`), ribs (`intent:rib`), boss holes (`op:cut`) |
| `revolve` | `sketch`, `profiles`, `axis` (`X`, `Y`, `Z`, sketch line `{sketch, entity}` or edge Ref), `angle` expr (default `360 deg`), `op` | `solid.revolve` | optional boss form |
| `fillet` | `edges[]` (Ref), `radius` expr | `solid.fillet` (native `Fillet{faces: Vec<FacePick>, edges: Vec<Position>, radius, …}`, `document.rs`, V; rule below) | rib roots, boss bases, outer edges |
| `draft` | `mode` (`faces`, `all_walls`); `faces[]` Ref (mode `faces`); `neutral` (plane Ref or std plane); `pull` (dir vector); `angle` expr; `exclude[]` Ref (`all_walls` only) | `faces`: `solid.draft` (`Draft{faces,angle,neutral,pull}`); `all_walls`: `solid.parting_draft` (`PartingDraft{plane,angle,exclude,…}`; V in `document.rs` and `crates/engine/src/frames_tests.rs`; **not listed in `docs/features.md`**, so the command name is V from the test, the user-doc entry is absent) | every wall, ≥0.5 deg (HDPE values come from `crates/dfm`, not here) |
| `shell` | `remove[]` (face Ref), `thickness` expr, `side` (`inside`, `outside`, `both`) | `solid.shell` (`side` maps to `Shell.direction`: `inside` (default) / `outside` / `both` = the wall straddles the faces, V, `document.rs`). Non-Solidcraft exporters that cannot do `both` stop with an error naming the feature (no silent fallback). | lid wall |
| `pattern` | `seeds[]` (feature ids); `linear{dir1:Ref or axis, n1, d1, dir2?, n2?, d2?}` or `circular{axis, n, angle, equal:true}`; `skip[]` (instance indices) | `solid.pattern.rectangular`, `solid.pattern.circular` | bosses, ribs, snaps |
| `snap` | `at` (face Ref plus point), `direction` (arm growth), `hook` (catch direction), `length`, `thickness`, `width`, `catch_depth`, `catch_length`, `base_height?`, `new_body`, `body?` | `plastic.snap_fit` (native) | latch undercut (Q10) |

Sketch plane: `plane` is `XY`, `XZ`, `YZ`, `{std: "XY"|"XZ"|"YZ", offset: expr}` or
`{face: Ref, offset: expr}`. `offset` is along the plane normal and may be negative.

| plane | u | v | normal |
| --- | --- | --- | --- |
| XY | +X | +Y | +Z |
| XZ | +X | -Z | +Y |
| YZ | +Y | +Z | +X |

These are Solidcraft's origin planes (V: `solidcore/crates/cad-values/src/plane.rs`). The plane `{std:"XZ", offset:"e"}` is at y = e. Many CAD tools and libraries point the XZ plane the other way, so an exporter maps points through this table. On a face plane the normal is the outward face normal, the origin is the model origin projected on the plane, and u is model +X projected on the plane (model +Y if the normal is parallel to X); v = normal x u. This one rule holds for every face, and (u, v, normal) is always right-handed: on a face with normal -Z, u is +X and v is -Y. This is not the frame that Solidcraft takes from a picked face (the surface's own axes), so the translator gives the frame explicitly (A; settle in FT-5). An exporter must give this frame in every target, also when the target has a different sketch frame.

Extrude: `distance` goes along +normal, `flip` reverses it. `two_sides:[a,b]` is a along +normal and b along -normal. `profiles:"all"` is each closed loop; loops must not cross; a loop inside a loop is a hole. An exporter stops on `taper`, `through_all` and profile indices until this section gives their direction and order.

`snap` mirrors `FeatureKind::SnapFit` (V) except two differences: `at` is a `Ref` (Solidcraft's field is `position: FacePick`, a bare point; the writer emits `hint.point` as `position` in the `plastic.snap_fit` command, and uses `name` only to check that point, see §4), and `body: Option<BodyName>` is carried through as Solidcraft's `body` (the target body; `new_body: true` makes the snap its own body).

Fillet rule (native): Solidcraft's `Fillet` stores `faces: Vec<FacePick>` (all boundary edges of those faces) and `edges: Vec<Position>` (reference points; each re-finds the nearest edge; V). An ftree edge `Ref` maps to an `edges` entry equal to its `hint.point` (the edge midpoint). `faces` is left empty.

**Lowering (V for the need, A for the geometry):** targets other than Solidcraft get `snap` lowered to `sketch` (arm plus catch profile in the plane spanned by `direction` and `hook`, through `at.point`) plus `extrude{op:join, extent:{symmetric: width}}`. `draft{mode:all_walls}` is lowered to `mode:faces` with the face list worked out by Solidcraft at write time. Lowering lives in `ftree::lower`. The exporters see only the 7 core kinds. Settle the snap geometry by a volume check: native vs lowered within 0.5 % (ticket FT-7).

Bosses, ribs and the side-action undercut are **not** separate kinds: they are `extrude` or `snap` plus `intent`. The side action itself belongs to `crates/mold`.

## 3. Parameters

`tree.json` → `params[]`: `{name, expr, kind, comment?}`.

| Rule | Value |
| --- | --- |
| Names | `[A-Za-z_][A-Za-z0-9_]*`, unique; reserved: target keywords (`pi`, `e`, `PI`), every `doc::expr` unit name (`mm`, `cm`, `m`, `um`, `µm`, `μm`, `in`, `inch`, `ft`, `yd`, `km`, `mil`, `nm`, `deg`, `rad`, `g`, `kg`, `lb`, `ml`, `mm³`, `cm³`, `m³`, `in³`, `ft³`, `mm²`, `cm²`, `m²`, `in²`, `ft²`; `crates/doc/src/expr.rs` `UNITS`) and every `doc::expr` function name (`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sqrt`, `abs`, `min`, `max`, `floor`, `ceil`, `round`, `if`, `lt`, `le`, `gt`, `ge`, `eq`, `ne`, `exp`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `ln`, `log`, `log10`, `sign`, `hypot`, `pow`, `trunc`, `mod`; `FUNCTIONS`) |
| Kinds | `length`, `angle`, `count` (integer, 0 to 1000000 inclusive), `ratio` (no unit) |
| Default units | `units: {length: "mm", angle: "deg"}` at tree level; a bare number takes the default of its slot's kind (same rule as `expr.rs`, V) |
| Units allowed in text | `mm`, `cm`, `m`, `in`, `deg`, `rad` |
| Portable grammar (the subset every target accepts) | numbers, units on numbers, names, `+ - * /`, `^`, parentheses, unary minus, `sqrt abs min max sin cos tan`. No `atan2` and no conditionals. `atan2` is left out because it needs both arguments in the same unit (V: `expr.rs` rejects `atan2(1 mm, 1 deg)`) and its availability, argument order and angle unit are not checked for the other targets (A); M1 needs none. (Solidcraft itself accepts `,` and also `;` as the argument separator, V: `expr.rs` maps `;` to `,`, so the separator is not the reason.) A writer rejects anything outside it (error names the param). |
| Expression reading (pinned to `doc::expr`; targets must match) | A unit binds to the number before it and keeps its own `^` power (`3 mm^2` = 3 mm², `sqrt(4 mm^2)` = 2 mm, `2^3 mm` = 8 mm); a fraction before a unit is part of that value (`1/2 in` = 0.5 in = 12.7 mm, `1 in / 1/2 in` = 2); `^` is right-associative (`2^3^2` = 512) and unary minus is looser than `^` (`-2^2` = -4) |
| Evaluation | `ftree` delegates to `doc::expr` (V that it exists; A that its API can be called without a whole `Document`; settle by reading `expr.rs` past line 60) |
| Order | a param may name only earlier params; cycles are a write error |
| Feature fields | expressions may name params; literals are allowed |
| Export | each target gets the params as its own named parameters (§6) and each field as translated expression text; if translation fails → an expression that names a parameter stops the export (§3a); any other becomes its literal value plus a `# ftree: literal for <field>` line in the script header |

### 3a. Coordinates drive the sketch in the target

Every coordinate and radius is a driving dimension in the target, with the translated expression as its text. A number with no link to the parameters is allowed only for a literal.

- Points: one u and one v dimension from the sketch origin. Lines that meet share the point.
- Circle: centre plus radius. Arc: centre, p0, and one coordinate of p1 (three points are too many).
- Literal zero (one number that is 0, with or without a unit or a minus sign): align the point with the origin; make no zero dimension. An expression that is 0 only at the current values (`H-20 mm` at `H` = 20 mm) is not a literal zero: the script stops and names the feature and the field, because an aligned point would stay at 0 when `H` changes. A radius of 0 is also an error.
- Negative value: the exporter may write the dimension as `-(expr)`. A parameter change that changes the sign of a coordinate, or that makes it 0, is not supported: the check reports it, it does not guess. No coordinate goes from 0 to another value, because only a literal is 0 in an exported sketch and a literal does not change.
- `constraints[]` stays advisory. Exporters ignore it and say so in the report.
- Every sketch must be fully constrained. If it is not, the script stops.
- Each `join` must touch the body. After each feature the body is one solid; only `op: new` or a `snap` with `new_body: true` adds another body.
- A target may rename a parameter that collides with its own names. The report lists each rename.
- Until FT-5 lands, `model.step` may come from the source CAD; `manifest.measure.source` is then `"source"`, else `"solidcraft"` (the container does not write this field yet).

## 4. References (topological naming)

`Ref = { name, hint }`, stored on every face or edge use.

| Field | Content | Source |
| --- | --- | --- |
| `name` | Solidcraft `FaceName`/`EdgeName` text (`F3:side:l2`, `F2:top`, `F5:blend(F2:top|F3:side:l1)`, edge = `faceA|faceB`, `~k` tie) | `persistent_name.rs` (V) |
| `hint.point` | a point on the entity, mm, model frame: face → an interior point (what Solidcraft receives as a `FacePick`); edge → midpoint (a `Position`) | worked out by Solidcraft on each write (A: settle in FT-6) |
| `hint.normal` / `hint.tangent` | unit vector at the point (faces / edges) | same |
| `hint.surface` | `plane`, `cylinder`, `cone`, `sphere`, `torus`, `bspline`, `line`, `circle` | same |
| `hint.feature` | the creating feature id (from `name`; also stored as its own field so readers can query by feature) | derived |

`hint.pick` (optional): `[expr, expr, expr]`, the hint point as expressions, model frame. At the write values it must equal `hint.point` within 0.01 mm, or the write fails.

**At load,** a tree is refused when a plane `offset` or a `pick` item is empty, is not a portable expression, names a parameter that the tree does not have, or does not give a length, and when `pick` is more than 0.01 mm from `point` at the parameter values in the tree.

**The exporter must check the rest,** because the loader cannot. It evaluates every other expression field and stops with the feature and the field on an error. It resolves each `Ref` on real geometry (items 2 to 4 below), also at changed parameter values. It applies the rules of section 3a.

Resolution order in every target:
1. **Solidcraft:** the native rule is points only. A **face** `Ref` is passed as `hint.point`, a bare `FacePick` (V: `points.rs:44`; scripts take points only). `name` is **not** resolved by Solidcraft's commands. `ftree` uses it itself: (a) at write time, check that the face holding `hint.point` has this name (`doc::naming::face_names_at`, V that it exists and is `pub`; A that it is callable from `ftree` on the rebuilt `ModelState`); (b) after a rebuild, find the face with this name in `doc::naming::face_names(body)` and re-derive `hint.point` from it (A: settle in FT-6; fails the write if the name no longer exists or is ambiguous). An **edge** `Ref` likewise maps to its `hint.point` (edge midpoint) in `Fillet.edges: Vec<Position>`, and Solidcraft re-finds the nearest edge (V; see the fillet rule in §2).
2. **Others:** (a) the point is `hint.pick` at the current parameter values. With no `pick`, it is `hint.point`, and only while all parameters have their write values; else stop. (b) Candidates are ALL faces (or edges) within 0.01 mm of the point. Never use "nearest". (c) Keep those with the same `surface`, and `normal` (or `tangent`, either sign) within 1 deg. A hint field that is absent is not a filter: with no `surface`, surfaces are not compared; with no `normal` (or `tangent`), directions are not compared. Item 3 still applies, so this never takes one of several. The report names each absent field. (d) A different creating feature (`hint.feature`) gives a warning only, because a join can merge faces.
3. **Exactly one match or stop.** For 0 or for 2 or more, the script makes no feature, writes `{ref, feature, count, candidates}` to the report, and sets `ok:false`.
4. **After a parameter change in the target,** check mode resolves each `Ref` again and compares it with the face or edge that the feature uses. A difference sets `ok:false`.

Prefer a standard plane with an offset to a face `Ref` where both are possible.

## 5. Container layout

Zip, Deflate or stored; no ZIP64, no `..`, ≤10,000 entries, no duplicate names (same rules as Solidcraft's container, V). Reuse `crates/format/src/container.rs` if its reader is generic (A; settle by reading it first in FT-4).

**Checkbox:** a script part (`scripts/*`) that is written only when its target is selected in `--targets` (`--targets all` selects every one). An unselected target has no part and no `targets[]` entry. `manifest.json`, `tree.json` and `model.step` are always written.

```text
manifest.json            required; ≤64 KiB
tree.json                required; source of truth; canonical JSON (RFC 8785 JCS)
model.step               required; Solidcraft STEP export of the tree's rebuild
native/design.sc         optional; Solidcraft container for a lossless round trip
scripts/solidcraft.json  checkbox; command script (docs/scripts.md format)
scripts/fusion.py        checkbox; Fusion add-in script
scripts/freecad.py       checkbox; FreeCAD PartDesign macro
scripts/onshape.fs       checkbox; FeatureScript custom feature
scripts/onshape.rest.json checkbox; ordered BTMFeature bodies for the REST add-feature call
scripts/nx.py            checkbox; NX Open Python (docs-only, unverified)
scripts/solidworks.bas   checkbox; VBA macro source (docs-only, unverified)
cache/thumbnail.png      optional
```

`manifest.json`:

| Field | Meaning |
| --- | --- |
| `container` | `"ftree-container/1"`; reader refuses a higher major and warns on unknown fields (Solidcraft pattern, V) |
| `schema` | `"ftree-tree/1"` versioned **apart from** the container (same split as Solidcraft's `container.json` vs `document.json`, V); migrations step N→N+1, one function each |
| `parts[]` | `{path, role: tree, step, native, script or thumbnail, target?, sha256, bytes}`; sha256 = lowercase hex over the exact uncompressed bytes (V convention) |
| `tree_sha256` | hash of canonical `tree.json`; every generated part carries `from_tree_sha256` |
| `generator` | `{name:"ftree", version, solidcraft_commit, solidcraft_kernel}`: self-declared, not provenance |
| `measure` | `{bodies, volume_mm3, bbox_mm}` from the Solidcraft rebuild that wrote `model.step` |
| `targets[]` | `{target, status: verified, golden or docs-only}` |

Staleness rule: a part whose `from_tree_sha256 != tree_sha256` is stale. `verify` reports it, `export` regenerates it. STEP bytes are never compared for equality (STEP headers carry timestamps, A), only `measure`. No timestamps in `manifest.json`, so the same tree gives the same manifest.

### `tree.json` skeleton

```json
{"schema":"ftree-tree/1","units":{"length":"mm","angle":"deg"},
 "part":{"name":"lid","material":"HDPE","pull":[0,0,1]},
 "params":[{"name":"L","expr":"180 mm","kind":"length"},{"name":"W","expr":"120 mm","kind":"length"},{"name":"H","expr":"12 mm","kind":"length"},{"name":"t","expr":"2 mm","kind":"length"}],
 "features":[
  {"id":"F1","kind":"sketch","plane":"XY","entities":[
    {"line":{"p0":["-L/2","-W/2"],"p1":["L/2","-W/2"]}},
    {"line":{"p0":["L/2","-W/2"],"p1":["L/2","W/2"]}},
    {"line":{"p0":["L/2","W/2"],"p1":["-L/2","W/2"]}},
    {"line":{"p0":["-L/2","W/2"],"p1":["-L/2","-W/2"]}}]},
  {"id":"F2","kind":"extrude","sketch":"F1","profiles":"all","op":"new","extent":{"distance":"H"},"intent":"plate"},
  {"id":"F3","kind":"shell","remove":[{"name":"F2:start","hint":{"point":[0,0,0],"normal":[0,0,-1],"surface":"plane"}}],"thickness":"t","side":"inside","intent":"wall"},
  {"id":"F4","kind":"draft","mode":"all_walls","neutral":"XY","pull":[0,0,1],"angle":"1 deg"},
  {"id":"F5","kind":"snap","at":{"name":"F3:inner(F2:side:l1)","hint":{"point":[0,-58,6]}},"direction":[0,1,0],"hook":[0,0,-1],"length":"8 mm","thickness":"1.2 mm","width":"6 mm","catch_depth":"0.8 mm","catch_length":"1.5 mm","new_body":false,"intent":"latch"}]}
```

Skeleton geometry (W=120, t=2, H=12): the extrude's cap on the sketch plane (height 0) is named `F2:start`, the cap at height H is `F2:top` (V: `lineage.rs` `extrude_cap_role`); the shell removes `F2:start`. `l1` is assumed to be the sketch's first line, the wall at y=-W/2=-60 (A: depends on the sketch curve ids; settle in FT-6). Its inner face is at y=-W/2+t=-58, so the snap's hint point `[0,-58,6]` lies on it before the F4 draft; the 1 deg draft moves the wall about 0.1 mm at z=6, inside the name-lookup tolerance, and FT-6 works out the point again on the drafted face. The arm grows out of that face along `direction` `[0,1,0]` (V: "out of the face", `SnapFit.direction`, `document.rs`) into the cavity, length 8 mm to y=-50. The catch sticks out along `hook` `[0,0,-1]` (toward the open rim; V: `eval_more.rs` `local_frame(direction, hook)` puts the catch on the local +x side, which is `hook` made perpendicular to `direction`): at the arm tip, 0.8 mm deep, last 1.5 mm of the arm.

Skeleton defaults: a feature that omits `name` takes its `id`; one that omits `suppressed` is `false`. The skeleton above shows the F1 to F5 chain only (abridged: no ribs, bosses or patterns); `W` and `H` are defined in `params`.

## 6. Mapping per target

Lowered tree (7 core kinds) for all except Solidcraft. "V" = names fetched from the cited doc; "A" = not fetched or not reachable.

### Solidcraft (native; V, `docs/features.md`, `document.rs`)
| ftree | Command |
| --- | --- |
| params | `parameters.add` (new user parameter) and `parameters.change` (V, `docs/features.md`) |
| sketch / extrude / revolve / fillet / shell | `sketch.create` + `sketch.*`, `solid.extrude`, `solid.revolve`, `solid.fillet`, `solid.shell` |
| draft | `solid.draft`; `all_walls` → `solid.parting_draft` (V in `frames_tests.rs`; absent from `docs/features.md`) |
| pattern | `solid.pattern.rectangular`, `solid.pattern.circular` |
| snap | `plastic.snap_fit` (not lowered) |

### Fusion (Python API)
Doc: https://raw.githubusercontent.com/AutodeskFusion360/FusionAPIReference/main/Fusion_API_Documentation/files/Features.htm (V; Autodesk's official reference mirror; `help.autodesk.com` cloudhelp paths returned 404).
| ftree | API | Status |
| --- | --- | --- |
| params | `UserParameters.add(name, ValueInput, units, comment)` (…/files/UserParameters_add.htm) | V |
| sketch | `Sketches.add(planarEntity)` plus `sketchCurves.sketchLines`, etc. | A |
| extrude | `features.extrudeFeatures` (in Features.htm); faces via `ExtrudeFeature.startFaces/endFaces/sideFaces` (…/ExtrudeFeature.htm) | V |
| revolve / fillet | `revolveFeatures`, `filletFeatures` | V (collection names) |
| draft | `draftFeatures.createInput(inputFaces, plane, isTangentChain)` (…/DraftFeatures_createInput.htm) | V |
| shell | `shellFeatures.createInput(inputEntities, isTangentChain)` (…/ShellFeatures_createInput.htm) | V |
| pattern | `rectangularPatternFeatures`, `circularPatternFeatures` | V (collection names) |
| snap | **no API object** (no `snapFitFeatures` in Features.htm) → lowered | V |
| Ref resolve | `Component.findBRepUsingPoint(point, entityType, …)` (…/Component_findBRepUsingPoint.htm); `entityToken` is not stable over time (…/BRepFace_entityToken.htm) | V |

### FreeCAD (PartDesign Python)
Doc: FreeCAD source, `https://raw.githubusercontent.com/FreeCAD/FreeCAD/main/src/Mod/PartDesign/App/<File>.cpp` (V). The wiki (`wiki.freecad.org`) returns a bot-block page to fetches.
| ftree | Object (properties) | File | Status |
| --- | --- | --- | --- |
| params | Spreadsheet aliases plus `obj.setExpression(prop, expr)` | wiki unreachable | A |
| sketch | `Sketcher::SketchObject` + `Part.LineSegment`/`ArcOfCircle` | | A |
| extrude join/new | `PartDesign::Pad` (`Type, Length, Length2, SideType, UpToFace, TaperAngle, Direction…`) | FeaturePad.cpp | V |
| extrude cut | `PartDesign::Pocket` (inherits `FeatureExtrude`) | FeaturePocket.cpp | V |
| revolve | `PartDesign::Revolution` (`Axis, ReferenceAxis, Angle, Angle2, Type`) | FeatureRevolution.cpp | V |
| fillet | `PartDesign::Fillet` (`Radius, UseAllEdges`; edges via `Base` of DressUp, A) | FeatureFillet.cpp | V |
| draft | `PartDesign::Draft` (`Angle, NeutralPlane, PullDirection, Reversed`) | FeatureDraft.cpp | V |
| shell | `PartDesign::Thickness` (`Value, Mode, Join, Reversed, Intersection`) | FeatureThickness.cpp | V |
| pattern | `PartDesign::LinearPattern`, `PartDesign::PolarPattern` (`Originals, TransformMode` from `Transformed`; `Occurrences`, `Axis` from extensions) | FeatureLinearPattern.cpp, FeaturePolarPattern.cpp, FeatureTransformed.cpp | V |
| snap | lowered → Pad | — | V (no native object found; A that none exists) |
| Ref resolve | script-side `pick_face(shape, point, surface, normal)` (`surface` and `normal` optional, §4 item 2) → one `"FaceN"` subelement, or stop | — | A |

### Onshape (FeatureScript plus REST)
Docs: https://cad.onshape.com/FsDoc/library.html (V), https://onshape-public.github.io/docs/api-adv/featureaccess/ (V).
| ftree | FeatureScript | Status |
| --- | --- | --- |
| params | `setVariable` / `getVariable` | V |
| sketch | `newSketch`, `skLineSegment`…, `skSolve` | V (`newSketch`, `skSolve`); A (`sk*` entities) |
| extrude / revolve / fillet / draft / shell | `opExtrude`, `opRevolve`, `opFillet`, `opDraft`, `opShell` | V |
| pattern | `opPattern` | V |
| snap | lowered | V (no snap op seen; A that none exists) |
| Ref resolve | `qCreatedBy(id, EntityType.FACE)` ∩ `qContainsPoint(q, point)`, count via `size(evaluateQuery(...)) == 1` | V (`qCreatedBy`, `qContainsPoint`); A (`evaluateQuery`) |
| REST | `POST /api/v9/partstudios/d/{did}/{wvm}/{wvmid}/e/{eid}/features`; update `…/features/featureid/{fid}`; bodies carry `btType` (`BTMFeature-134`, `BTMSketch-151`) | V |

### NX Open (docs only, no licence)
Doc root: https://docs.sw.siemens.com/en-US/doc/209349590/ (the fetch showed only the title "NX Open Python Reference Guide"; class pages not reached). **Whole table A.**
| ftree | Builder |
| --- | --- |
| params | `workPart.Expressions.CreateExpression` |
| sketch | `SketchInPlaceBuilder` + `workPart.Curves` |
| extrude / revolve | `Features.ExtrudeBuilder`, `Features.RevolveBuilder` |
| fillet / draft / shell | `Features.EdgeBlendBuilder`, `Features.DraftBuilder`, `Features.ShellBuilder` |
| pattern | `Features.PatternFeatureBuilder` |
| Ref resolve | point-based face search in the script |

### SolidWorks API (docs only, no licence)
Doc root: https://help.solidworks.com/2024/english/api/sldworksapi/ (pages load client-side; the fetch got only navigation). **Whole table A.**
| ftree | IFeatureManager / other |
| --- | --- |
| params | `IEquationMgr.Add3` (global variables) |
| sketch | `ISketchManager.InsertSketch`, `CreateLine`, `CreateArc` |
| extrude / cut | `FeatureExtrusion3`, `FeatureCut4` |
| revolve / fillet | `FeatureRevolve2`, `FeatureFillet3` |
| draft / shell | `InsertMultiFaceDraft`, `InsertFeatureShell` |
| pattern | `FeatureLinearPattern5`, `FeatureCircularPattern5` |
| Ref resolve | `IModelDocExtension.SelectByID2` with a point |

## 7. Risks

| Risk | Mitigation |
| --- | --- |
| Snap lowering differs from the native `SnapFit` geometry | FT-7 volume equivalence ≤0.5 %; DFM strain checks run on the Solidcraft model only |
| Hint point lands on an edge, or 2 faces after a split | the writer moves the point to the face interior (a UV midpoint) and asserts that 1 face contains it; the scripts stop on count ≠ 1 |
| `doc::expr` and the target expression dialects differ | portable grammar subset (§3); a literal fallback, flagged in the script, only for a field that names no parameter (§3a) |
| NX and SolidWorks names are unverified | `targets[].status = docs-only`; golden-text tests only; first licence run fixes the names |
| Fork moves `FeatureKind`/command names | FT-5 golden script test fails on drift; pin `solidcraft_commit` in the manifest |
| Onshape and Fusion runs need accounts | golden tests in CI; a live run is Michael's one login step (keys via Bitwarden CLI) |

## 8. Verifier (done = all pass)

1. `cargo test -p ftree` green (schema, expr, refs, container tamper, lowering).
2. `ftree export fixtures/lid.tree.json --targets all --out lid.<ext>` then `ftree verify lid.<ext>` exits 0; flipping 1 byte in `tree.json` makes `verify` exit 1.
3. Round trip: `ftree rebuild lid.<ext> --measure`: 1 body, volume within 0.1 % of `manifest.measure`; changing param `t` and rebuilding keeps every `Ref` resolved (no stop).
4. FreeCAD: `ftree extract lid.<ext> --out dir` unpacks the container; then `freecadcmd dir/scripts/freecad.py` writes STEP; volume within 0.5 % of `manifest.measure`.
5. Fusion and Onshape: one live run each, volume within 0.5 % (Michael logs in once).

## 9. Tickets

| # | Title | Depends | Proving command |
| --- | --- | --- | --- |
| FT-1 | Lid fixture: `fixtures/lid.tree.json` (plate, shell, all-walls draft, 2 or more bosses, 2 or more ribs, fillets, 1 snap, patterns) plus expected `measure` range | none | `node scripts/ftree/check-fixture.mjs fixtures/lid.tree.json` exits 0 (lists the M1 features by `intent`) |
| FT-2 | Schema types plus serde plus JSON Schema file for `ftree-tree/1`; reject unknown kinds | FT-1 | `cargo test -p ftree --test schema` |
| FT-3 | Params: portable grammar, units, ordering, cycle error, evaluation through `doc::expr` | FT-2 | `cargo test -p ftree --test params` |
| FT-4 | Container write and read: manifest, JCS canonical tree, sha256 per part, staleness, limits (reuse `crates/format` if generic) | FT-2 | `cargo test -p ftree --test container` (a tamper fixture fails) |
| FT-5 | Solidcraft translator: tree → `scripts/solidcraft.json`; `FeatureTree::rebuild` runs it through `Engine::run_script` | FT-3 | `cargo test -p ftree --test rebuild_lid` (measure inside the FT-1 range) |
| FT-6 | Refs: parse and print through `persistent_name`; hint worked out at write time (interior point, normal, surface); single-match check | FT-5 | `cargo test -p ftree --test refs` (changing `t` keeps all refs resolved) |
| FT-7 | Lowering: `snap` → sketch plus extrude; `draft all_walls` → face list | FT-6 | `cargo test -p ftree --test lowering` (native vs lowered volume ≤0.5 %) |
| FT-8 | `ftree` CLI: `export`, `verify`, `extract`, `rebuild --measure`, `--targets` checkboxes, STEP plus `native/design.sc` | FT-4, FT-5 | `cargo run -p ftree -- verify target/lid.<ext>` exits 0; tampered file exits 1 |
| FT-9 | FreeCAD exporter plus headless run | FT-7, FT-8 | `cargo run -p ftree -- extract target/lid.<ext> --out target/lid && freecadcmd target/lid/scripts/freecad.py && node scripts/ftree/compare-measure.mjs target/lid` |
| FT-10 | Fusion exporter (golden), then one live run | FT-7, FT-8 | `cargo test -p ftree --test export_fusion` (golden); live: Michael runs the add-in once |
| FT-11 | Onshape exporter: FeatureScript plus REST bodies (golden), then one live push | FT-7, FT-8 | `cargo test -p ftree --test export_onshape`; live: `node scripts/ftree/onshape-push.mjs` (keys from Bitwarden CLI) |
| FT-12 | NX and SolidWorks exporters from docs (golden text, marked docs-only) | FT-7, FT-8 | `cargo test -p ftree --test export_docs_only` |

FT-9 to FT-12 can run in parallel once FT-8 lands. FT-3 and FT-4 can run in parallel after FT-2.
