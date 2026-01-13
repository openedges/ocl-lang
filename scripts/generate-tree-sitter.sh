#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
LOCAL_BIN="${ROOT_DIR}/tools/bin/tree-sitter"
if [[ -n "${TREE_SITTER_BIN:-}" ]]; then
  TREE_SITTER="${TREE_SITTER_BIN}"
elif [[ -x "${LOCAL_BIN}" ]]; then
  TREE_SITTER="${LOCAL_BIN}"
elif command -v tree-sitter >/dev/null 2>&1; then
  TREE_SITTER="$(command -v tree-sitter)"
else
  echo "tree-sitter CLI not found. Install it before generating parser sources." >&2
  exit 1
fi

cd "${ROOT_DIR}/crates/tree-sitter-ocl"

"${TREE_SITTER}" generate
