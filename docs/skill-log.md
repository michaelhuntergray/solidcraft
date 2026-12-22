# Skill log

## 2026-12-21 T-4346

- Merged the rules branch and current `origin/main` into the DFM crate branch.
- Removed the trailing blank line in `crates/dfm/Cargo.toml` after `git diff --check` found it.
- The crate schema tests passed (3 tests), and the URL script returned HTTP 200 for all 10 source URLs before the interrupted full CI run.
- The shared build lock and memory cap are required for the remaining Cargo checks.
- Review found that several cited pages did not support the stored numbers. Re-read the pages, removed unsupported values, and marked generic or conflicting guidance low confidence with warning severity.
- A test for two different pages on one host failed before the validator used normalized hosts. The same test and three other crate tests passed after the fix; the final scoped checks still need to run at the new head.

## 2026-12-21 T-4328

- Ran `node --test scripts/mcp/smoke.test.mjs` after writing the fake stdio MCP server test, then after the smoke script.
- Live check: `node scripts/mcp/smoke.mjs` with the verified CLI. Default headless `tools/list` omits `export`, so the script starts `mcp --headless --all-tools --allow-path <save-dir>`.
- Save of a new empty design wrote `empty.sc`. `--version` printed `solidcraft-cli 0.68.0`.
- `scripts/mcp/commands.txt` is the output of `<cli> commands`.

## 2026-12-21 T-4328 r1

- Review asked the smoke to print the native name of the file actually on disk after save, and to print `save wrote no file` when a success reply left the save dir empty.
- RED: `node --test scripts/mcp/smoke.test.mjs` failed the new case because stdout still held `empty.sc`.
- GREEN: the same command passed 3 tests. A fake server that claims save success and writes nothing printed `save wrote no file` and still exited 0 when the tools list was complete.
- Live check: `node scripts/mcp/smoke.mjs` exited 0 and printed `solidcraft-cli 0.68.0` and `empty.sc`, matching the file in the save dir.

## 2026-12-21 T-4354 FT-1

- Tried a Node test before the fixture and checker. It failed because the fixture did not exist.
- Added the tree fixture and structural checker. Four Node tests and the fixture command passed.
- The volume range is a provisional estimate. A CAD rebuild and reference resolution remain for FT-5 and FT-6. If more fixtures need this check, extend this script instead of copying it.
- Review round 1 found off-wall snaps, open ribs, and bosses below the top wall. Fixed the geometry and added RED tests for the checker rules. The second GREEN run passed 12 tests. The measure range now lives beside the tree because the schema reserves `manifest.measure` for a measured rebuild.

## 2026-12-21 T-4348

- Added `crates/mold` data: press and mold base values, each with a maker source or `unknown`.
- Worked: render the maker PDF page at 600 dpi with `pdftoppm` and read the drawing callouts; the text extract does not show them.
- A callout with no label (4-ø28 on the platen) is recorded as holes, not as the ejector pattern.
- The package name is `solidcraft-mold`, so the test command is `cargo test -p solidcraft-mold`.
