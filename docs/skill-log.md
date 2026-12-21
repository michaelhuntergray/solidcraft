# Skill log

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
