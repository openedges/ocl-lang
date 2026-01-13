#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
SUITE_FILTER=""
SKIP_CONFORMANCE=0
SKIP_VALIDATION=0
CONFORMANCE_DIR="${CONFORMANCE_DIR:-}"
DUPLICATE_MODE=""
SKIP_CONFORMANCE_TESTS=0
SKIP_TREE_SITTER=0
CONFORMANCE_ENV=()
validate_args=()
report_args=()

usage() {
  echo "Usage: $0 [--suite NAME] [--skip-conformance] [--skip-validation] [--dir PATH]" >&2
  echo "          [--skip-conformance-tests] [--skip-tree-sitter] [--fail-duplicates | --no-warn-duplicates]" >&2
  echo "Environment: CONFORMANCE_DIR=/path/to/conformance, CONFORMANCE_SUITE=NAME" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --suite)
      SUITE_FILTER="${2:-}"
      if [[ -z "${SUITE_FILTER}" ]]; then
        echo "missing value for --suite" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --skip-conformance)
      SKIP_CONFORMANCE=1
      shift
      ;;
    --skip-validation)
      SKIP_VALIDATION=1
      shift
      ;;
    --skip-conformance-tests)
      SKIP_CONFORMANCE_TESTS=1
      shift
      ;;
    --skip-tree-sitter)
      SKIP_TREE_SITTER=1
      shift
      ;;
    --fail-duplicates)
      DUPLICATE_MODE="--fail-duplicates"
      shift
      ;;
    --no-warn-duplicates)
      DUPLICATE_MODE="--no-warn-duplicates"
      shift
      ;;
    --dir)
      CONFORMANCE_DIR="${2:-}"
      if [[ -z "${CONFORMANCE_DIR}" ]]; then
        echo "missing value for --dir" >&2
        usage
        exit 1
      fi
      shift 2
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

echo "Checking prerequisites..."
"${ROOT_DIR}/scripts/check-prereqs.sh" --strict

if [[ -z "${SUITE_FILTER}" && -n "${CONFORMANCE_SUITE:-}" ]]; then
  SUITE_FILTER="${CONFORMANCE_SUITE}"
fi

if [[ -n "${CONFORMANCE_DIR}" ]]; then
  CONFORMANCE_ENV+=(CONFORMANCE_DIR="${CONFORMANCE_DIR}")
fi
if [[ -n "${SUITE_FILTER}" ]]; then
  CONFORMANCE_ENV+=(CONFORMANCE_SUITE="${SUITE_FILTER}")
fi

run_cargo_tests() {
  if [[ "${#CONFORMANCE_ENV[@]}" -gt 0 ]]; then
    env "${CONFORMANCE_ENV[@]}" "$@"
  else
    "$@"
  fi
}

if [[ "${SKIP_CONFORMANCE_TESTS}" -eq 1 ]]; then
  echo "Running cargo tests (excluding conformance)..."
  run_cargo_tests cargo test -p ocl-lang --tests -- --skip conformance_suites
else
  echo "Running cargo tests..."
  run_cargo_tests cargo test
fi

if [[ "${SKIP_TREE_SITTER}" -eq 1 ]]; then
  echo "Skipping tree-sitter corpus tests."
else
  echo "Running tree-sitter corpus tests..."
  "${ROOT_DIR}/scripts/tree-sitter-test.sh"
fi

if [[ "${SKIP_CONFORMANCE}" -eq 0 ]]; then
  if [[ "${SKIP_VALIDATION}" -eq 0 ]]; then
    echo "Validating conformance fixtures..."
    validate_args=()
    if [[ -n "${CONFORMANCE_DIR}" ]]; then
      validate_args+=(--dir "${CONFORMANCE_DIR}")
    fi
    if [[ -n "${SUITE_FILTER}" ]]; then
      validate_args+=(--suite "${SUITE_FILTER}")
    fi
    if [[ -n "${DUPLICATE_MODE}" ]]; then
      validate_args+=("${DUPLICATE_MODE}")
    fi
    if [[ "${#validate_args[@]:-0}" -gt 0 ]]; then
      "${ROOT_DIR}/scripts/validate-conformance.sh" "${validate_args[@]}"
    else
      "${ROOT_DIR}/scripts/validate-conformance.sh"
    fi
  fi

  echo "Running conformance report..."
  report_args=()
  if [[ -n "${CONFORMANCE_DIR}" ]]; then
    report_args+=(--dir "${CONFORMANCE_DIR}")
  fi
  if [[ -n "${SUITE_FILTER}" ]]; then
    report_args+=(--suite "${SUITE_FILTER}")
  fi
  if [[ "${#report_args[@]}" -gt 0 ]]; then
    cargo run -p ocl-lang --bin conformance_report -- "${report_args[@]}"
  else
    cargo run -p ocl-lang --bin conformance_report
  fi
fi

echo "Release checks completed."
