#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CONFORMANCE_DIR="${CONFORMANCE_DIR:-${ROOT_DIR}/tests/conformance}"
SUITE_FILTER=""

usage() {
  echo "Usage: $0 [--suite NAME] [--dir PATH]" >&2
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

if [[ -z "${SUITE_FILTER}" && -n "${CONFORMANCE_SUITE:-}" ]]; then
  SUITE_FILTER="${CONFORMANCE_SUITE}"
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 not found. Install Python to run conformance report." >&2
  exit 1
fi

python3 - "${CONFORMANCE_DIR}" "${SUITE_FILTER}" <<'PY'
import json
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
suite_filter = sys.argv[2] if len(sys.argv) > 2 else ""
if not root.exists():
    print(f"Missing conformance directory: {root}", file=sys.stderr)
    sys.exit(1)

files = sorted(root.rglob("*.json"))
if not files:
    print("No conformance JSON files found.", file=sys.stderr)
    sys.exit(1)

rows = []
total = 0
for path in files:
    try:
        data = json.loads(path.read_text())
    except Exception as exc:
        print(f"Failed to read {path}: {exc}", file=sys.stderr)
        sys.exit(1)
    suite = data.get("suite", path.stem)
    if suite_filter:
        if suite_filter.lower() not in suite.lower():
            continue
    tests = data.get("tests", [])
    count = len(tests) if isinstance(tests, list) else 0
    rows.append((suite, count, str(path)))
    total += count

name_width = max(len(row[0]) for row in rows + [("Suite", 0, "")])
count_width = max(len(str(row[1])) for row in rows + [("Suite", 0, "")])

if suite_filter and not rows:
    print(f"No conformance suites matched filter: {suite_filter}", file=sys.stderr)
    sys.exit(1)

print(f"{'Suite'.ljust(name_width)}  {'Count'.rjust(count_width)}  File")
print(f"{'-' * name_width}  {'-' * count_width}  {'-' * 4}")
for suite, count, path in rows:
    print(f"{suite.ljust(name_width)}  {str(count).rjust(count_width)}  {path}")
print()
print(f"Total tests: {total}")
PY
