#!/usr/bin/env bash
set -euo pipefail

SOURCE=${1:-}
TARGET="$(dirname "$0")/../tests/conformance"

if [[ -z "${SOURCE}" ]]; then
  echo "Usage: $0 /path/to/eclipse-ocl-tests" >&2
  exit 1
fi

if [[ ! -d "${SOURCE}" ]]; then
  echo "Source directory not found: ${SOURCE}" >&2
  exit 1
fi

mkdir -p "${TARGET}/eclipse"

python3 "$(dirname "$0")/extract-eclipse-tests.py" \
  --source "${SOURCE}" \
  --output "${TARGET}/eclipse"

echo "Extracted Eclipse OCL tests into ${TARGET}/eclipse."
