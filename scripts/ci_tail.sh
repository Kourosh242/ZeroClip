#!/usr/bin/env bash
# TEMPORARY helper (removed before the v1.4.0 merge).
# Reads a raw CI log that the runner published to the `ci-logs` branch.
# Usage: scripts/ci_tail.sh <run-id|name.txt> [grep-pattern]
set -euo pipefail
name="${1:?usage: ci_tail.sh <run-id|file.txt> [pattern]}"
pattern="${2:-}"
out_dir="${TMPDIR:-/tmp}/zc-ci"
mkdir -p "$out_dir"
file="$out_dir/$name.txt"
if [ ! -s "$file" ]; then
  gh api "repos/Kourosh242/ZeroClip/contents/logs/$name.txt?ref=ci-logs" \
    --jq '.content' | tr -d '\n' | base64 -d > "$file"
fi
if [ -n "$pattern" ]; then
  grep -n -E "$pattern" "$file" || true
else
  cat "$file"
fi
