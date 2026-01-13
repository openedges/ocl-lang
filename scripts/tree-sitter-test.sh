#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TREE_SITTER_BIN="${TREE_SITTER_BIN:-${ROOT_DIR}/tools/bin/tree-sitter}"

if [[ ! -x "${TREE_SITTER_BIN}" ]]; then
  if command -v tree-sitter >/dev/null 2>&1; then
    TREE_SITTER_BIN="$(command -v tree-sitter)"
  else
    echo "tree-sitter CLI not found. Install it before running tests." >&2
    exit 1
  fi
fi

mkdir -p "${ROOT_DIR}/.tree-sitter-home"
cd "${ROOT_DIR}/crates/tree-sitter-ocl"
HOME="${ROOT_DIR}/.tree-sitter-home" "${TREE_SITTER_BIN}" test
