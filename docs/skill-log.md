# Skill log

## 2026-12-21 T-4328

- Ran `node --test scripts/mcp/smoke.test.mjs` after writing the fake stdio MCP server test, then after the smoke script.
- Live check: `node scripts/mcp/smoke.mjs` with the verified CLI. Default headless `tools/list` omits `export`, so the script starts `mcp --headless --all-tools --allow-path <save-dir>`.
- Save of a new empty design wrote `empty.sc`. `--version` printed `solidcraft-cli 0.68.0`.
- `scripts/mcp/commands.txt` is the output of `<cli> commands`.
