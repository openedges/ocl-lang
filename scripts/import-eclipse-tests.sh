#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE=""
TARGET="${CONFORMANCE_OUTPUT:-${ROOT_DIR}/tests/conformance}"
CLEAN=0

usage() {
  echo "Usage: $0 [--source /path/to/eclipse-ocl-tests] [--output /path/to/conformance] [--clean]" >&2
  echo "Or set ECLIPSE_OCL_TESTS=/path/to/eclipse-ocl-tests" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --source)
      SOURCE="${2:-}"
      if [[ -z "${SOURCE}" ]]; then
        echo "missing value for --source" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --output)
      TARGET="${2:-}"
      if [[ -z "${TARGET}" ]]; then
        echo "missing value for --output" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --clean)
      CLEAN=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      if [[ -z "${SOURCE}" ]]; then
        SOURCE="$1"
        shift
      else
        echo "unknown argument: $1" >&2
        usage
        exit 1
      fi
      ;;
  esac
done

SOURCE="${SOURCE:-${ECLIPSE_OCL_TESTS:-}}"

if [[ -z "${SOURCE}" ]]; then
  usage
  exit 1
fi

if [[ ! -d "${SOURCE}" ]]; then
  echo "Source directory not found: ${SOURCE}" >&2
  exit 1
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 not found. Install Python to import Eclipse tests." >&2
  exit 1
fi

if [[ "${CLEAN}" -eq 1 && -d "${TARGET}/eclipse" ]]; then
  if [[ "${TARGET}" == "/" || "${TARGET}" == "." || "${TARGET}" == "${HOME}" || "${TARGET}" == "${ROOT_DIR}" ]]; then
    echo "Refusing to clean unsafe target: ${TARGET}" >&2
    exit 1
  fi
  rm -rf "${TARGET}/eclipse"
fi

mkdir -p "${TARGET}/eclipse"

python3 "$(dirname "$0")/extract-eclipse-tests.py" \
  --source "${SOURCE}" \
  --output "${TARGET}/eclipse"

echo "Extracted Eclipse OCL tests into ${TARGET}/eclipse."
