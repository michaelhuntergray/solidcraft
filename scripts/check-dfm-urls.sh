#!/usr/bin/env bash
# Check that every source URL in the DFM rule files returns HTTP 200.
# Usage: scripts/check-dfm-urls.sh [rules.json ...]
set -u
cd "$(dirname "$0")/.." || exit 2
files=("$@")
[ ${#files[@]} -eq 0 ] && files=(crates/dfm/rules/*.json)
UA='Mozilla/5.0 (X11; Linux x86_64) Chrome/124.0 Safari/537.36'
fail=0
while IFS= read -r url; do
  code=000
  for _ in 1 2 3; do
    code=$(curl -sS -L -o /dev/null -m 30 -A "$UA" -w '%{http_code}' "$url" 2>/dev/null || true)
    [ "$code" = "429" ] || [ "$code" = "000" ] || break
    sleep 5
  done
  if [ "$code" = "200" ]; then
    echo "ok   $url"
  else
    echo "FAIL ${code:-000} $url"
    fail=1
  fi
done < <(jq -r '.rules[].sources[]' "${files[@]}" | sort -u)
exit $fail
