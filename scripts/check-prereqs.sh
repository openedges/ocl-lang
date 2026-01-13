#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
LOCAL_TREE_SITTER="${ROOT_DIR}/tools/bin/tree-sitter"
STRICT=0
VERSIONS=0

usage() {
  echo "Usage: $0 [--strict] [--versions]" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --strict)
      STRICT=1
      shift
      ;;
    --versions)
      VERSIONS=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      usage
      exit 1
      ;;
  esac
done

missing=()
missing_optional=()

print_version() {
  local label="$1"
  shift
  if [[ "${VERSIONS}" -eq 1 ]]; then
    local output
    output=$("$@" 2>&1 | head -n 1 | tr -d '\r' || true)
    if [[ -n "${output}" ]]; then
      printf "  %s version: %s\n" "${label}" "${output}"
    fi
  fi
}

check_cmd() {
  local label="$1"
  local cmd="$2"
  local required="$3"
  shift 3
  if command -v "${cmd}" >/dev/null 2>&1; then
    printf "%-12s ok (%s)\n" "${label}" "$(command -v "${cmd}")"
    if [[ "$#" -gt 0 ]]; then
      print_version "${label}" "${cmd}" "$@"
    fi
    return 0
  fi
  if [[ "${required}" == "optional" ]]; then
    printf "%-12s optional (missing)\n" "${label}"
    missing_optional+=("${label}")
    return 1
  fi
  printf "%-12s missing\n" "${label}"
  missing+=("${label}")
  return 1
}

echo "Checking toolchain prerequisites..."
check_cmd "cargo" "cargo" "required" "--version"
check_cmd "rustc" "rustc" "required" "--version"
check_cmd "python3" "python3" "optional" "--version"
check_cmd "java" "java" "optional" "-version"
check_cmd "mvn" "mvn" "optional" "-version"

if [[ -n "${TREE_SITTER_BIN:-}" ]]; then
  if [[ -x "${TREE_SITTER_BIN}" ]]; then
    printf "%-12s ok (%s)\n" "tree-sitter" "${TREE_SITTER_BIN}"
    print_version "tree-sitter" "${TREE_SITTER_BIN}" "--version"
  else
    printf "%-12s optional (TREE_SITTER_BIN=%s missing)\n" "tree-sitter" "${TREE_SITTER_BIN}"
    missing_optional+=("tree-sitter")
  fi
elif [[ -x "${LOCAL_TREE_SITTER}" ]]; then
  printf "%-12s ok (%s)\n" "tree-sitter" "${LOCAL_TREE_SITTER}"
  print_version "tree-sitter" "${LOCAL_TREE_SITTER}" "--version"
else
  check_cmd "tree-sitter" "tree-sitter" "optional" "--version"
fi

if [[ "${#missing[@]}" -gt 0 ]]; then
  printf "\nMissing required tools: %s\n" "$(IFS=", "; echo "${missing[*]}")"
  if [[ "${STRICT}" -eq 1 ]]; then
    exit 1
  fi
fi
if [[ "${#missing_optional[@]}" -gt 0 ]]; then
  printf "\nMissing optional tools: %s\n" "$(IFS=", "; echo "${missing_optional[*]}")"
fi

if [[ "${#missing[@]}" -eq 0 && "${#missing_optional[@]}" -eq 0 ]]; then
  echo "All prerequisites are available."
fi
