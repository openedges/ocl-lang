#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CONFORMANCE_DIR="${CONFORMANCE_DIR:-${ROOT_DIR}/tests/conformance}"
SUITE_FILTER=""
WARN_DUPLICATES=1
FAIL_DUPLICATES=0

usage() {
  echo "Usage: $0 [--dir PATH] [--suite NAME] [--warn-duplicates] [--fail-duplicates] [--no-warn-duplicates]" >&2
  echo "Environment: CONFORMANCE_DIR=/path/to/conformance, CONFORMANCE_SUITE=NAME" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dir)
      CONFORMANCE_DIR="${2:-}"
      if [[ -z "${CONFORMANCE_DIR}" ]]; then
        echo "missing value for --dir" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --suite)
      SUITE_FILTER="${2:-}"
      if [[ -z "${SUITE_FILTER}" ]]; then
        echo "missing value for --suite" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --warn-duplicates)
      WARN_DUPLICATES=1
      FAIL_DUPLICATES=0
      shift
      ;;
    --fail-duplicates)
      WARN_DUPLICATES=1
      FAIL_DUPLICATES=1
      shift
      ;;
    --no-warn-duplicates)
      WARN_DUPLICATES=0
      FAIL_DUPLICATES=0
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

if [[ -z "${SUITE_FILTER}" && -n "${CONFORMANCE_SUITE:-}" ]]; then
  SUITE_FILTER="${CONFORMANCE_SUITE}"
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 not found. Install Python to validate conformance fixtures." >&2
  exit 1
fi

python3 - "${CONFORMANCE_DIR}" "${SUITE_FILTER}" "${WARN_DUPLICATES}" "${FAIL_DUPLICATES}" <<'PY'
import json
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
suite_filter = sys.argv[2].lower() if len(sys.argv) > 2 else ""
warn_duplicates = bool(int(sys.argv[3])) if len(sys.argv) > 3 else True
fail_duplicates = bool(int(sys.argv[4])) if len(sys.argv) > 4 else False

if not root.exists():
    print(f"Missing conformance directory: {root}", file=sys.stderr)
    sys.exit(1)

known_types = {
    "Boolean",
    "Integer",
    "Real",
    "String",
    "UnlimitedNatural",
    "Bag",
    "Set",
    "OrderedSet",
    "Sequence",
    "Tuple",
    "EnumLiteral",
    "Expression",
    "ContainsAll",
    "Null",
    "Invalid",
}

errors = []
warnings = []
tests_total = 0
suite_count = 0
files = sorted(root.rglob("*.json"))
if not files:
    print(f"No conformance JSON files found in: {root}", file=sys.stderr)
    sys.exit(1)

def err(path, message):
    errors.append(f"{path}: {message}")

def is_int(value):
    return isinstance(value, int) and not isinstance(value, bool)

for path in files:
    try:
        data = json.loads(path.read_text())
    except Exception as exc:
        err(path, f"failed to parse json ({exc})")
        continue

    if not isinstance(data, dict):
        err(path, "root is not an object")
        continue

    suite = data.get("suite")
    if not isinstance(suite, str) or not suite.strip():
        err(path, "missing or invalid suite name")
        suite = ""

    if suite_filter and suite_filter not in suite.lower():
        continue
    suite_count += 1

    tests = data.get("tests")
    if not isinstance(tests, list):
        err(path, "missing or invalid tests list")
        continue

    name_counts = {}
    for idx, test in enumerate(tests):
        tests_total += 1
        if not isinstance(test, dict):
            err(path, f"test[{idx}] is not an object")
            continue

        name = test.get("name")
        expression = test.get("expression")
        expected = test.get("expected")
        if not isinstance(name, str) or not name.strip():
            err(path, f"test[{idx}] missing name")
        else:
            name_counts[name] = name_counts.get(name, 0) + 1
        if not isinstance(expression, str) or not expression.strip():
            err(path, f"test[{idx}] missing expression")
        if not isinstance(expected, dict):
            err(path, f"test[{idx}] expected is not an object")
            continue

        etype = expected.get("type")
        if not isinstance(etype, str):
            err(path, f"test[{idx}] expected.type missing or invalid")
            continue

        if etype not in known_types:
            err(path, f"test[{idx}] unknown expected.type '{etype}'")
            continue

        if etype == "Boolean":
            if not isinstance(expected.get("value"), bool):
                err(path, f"test[{idx}] Boolean missing value")
        elif etype == "Integer":
            if not is_int(expected.get("value")):
                err(path, f"test[{idx}] Integer missing value")
        elif etype == "Real":
            value = expected.get("value")
            if not isinstance(value, (int, float)) or isinstance(value, bool):
                err(path, f"test[{idx}] Real missing value")
        elif etype == "String":
            if not isinstance(expected.get("value"), str):
                err(path, f"test[{idx}] String missing value")
        elif etype == "UnlimitedNatural":
            value = expected.get("value")
            if value is not None and not is_int(value):
                err(path, f"test[{idx}] UnlimitedNatural value must be null or integer")
        elif etype in {"Bag", "Set", "OrderedSet", "Sequence"}:
            if not isinstance(expected.get("value"), list):
                err(path, f"test[{idx}] {etype} missing value list")
        elif etype == "Tuple":
            if not isinstance(expected.get("value"), dict):
                err(path, f"test[{idx}] Tuple missing value object")
        elif etype == "EnumLiteral":
            type_name = expected.get("type_name") or expected.get("enum")
            literal = expected.get("literal")
            if not isinstance(type_name, str) or not type_name.strip():
                err(path, f"test[{idx}] EnumLiteral missing type_name/enum")
            if not isinstance(literal, str) or not literal.strip():
                err(path, f"test[{idx}] EnumLiteral missing literal")
        elif etype in {"Expression", "ContainsAll"}:
            if not isinstance(expected.get("expression"), str):
                err(path, f"test[{idx}] {etype} missing expression")

    duplicates = [name for name, count in name_counts.items() if count > 1]
    if duplicates and warn_duplicates:
        warnings.append(f"{path}: duplicate test names ({len(duplicates)})")
    if duplicates and fail_duplicates:
        errors.append(f"{path}: duplicate test names ({len(duplicates)})")

if errors:
    print("Conformance validation failed:", file=sys.stderr)
    for item in errors:
        print(f"- {item}", file=sys.stderr)
    print(f"\nErrors: {len(errors)}", file=sys.stderr)
    sys.exit(1)

if suite_filter and suite_count == 0:
    print(f"No conformance suites matched filter: {suite_filter}", file=sys.stderr)
    sys.exit(1)

if warnings:
    print("Conformance validation warnings:", file=sys.stderr)
    for item in warnings:
        print(f"- {item}", file=sys.stderr)
    print(f"\nWarnings: {len(warnings)}", file=sys.stderr)

print(f"Conformance validation passed. Suites: {suite_count}  Tests: {tests_total}")
PY
