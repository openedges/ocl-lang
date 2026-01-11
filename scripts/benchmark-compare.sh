#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
EXPRESSIONS_FILE="${ROOT_DIR}/benchmarks/expressions.txt"
DEFAULT_ECLIPSE_OCL_JAR="${ROOT_DIR}/tools/eclipse-ocl-cli/target/eclipse-ocl-cli.jar"
ECLIPSE_OCL_JAR=${ECLIPSE_OCL_JAR:-${DEFAULT_ECLIPSE_OCL_JAR}}
OCL_EVAL_BIN=${OCL_EVAL_BIN:-}
ITERATIONS=${ITERATIONS:-50}
WARMUP=${WARMUP:-1}
PERF_TOLERANCE=${PERF_TOLERANCE:-0}

if [[ ! -f "${EXPRESSIONS_FILE}" ]]; then
  echo "Missing expressions file: ${EXPRESSIONS_FILE}" >&2
  exit 1
fi

if [[ ! -f "${ECLIPSE_OCL_JAR}" ]]; then
  if [[ "${ECLIPSE_OCL_JAR}" == "${DEFAULT_ECLIPSE_OCL_JAR}" ]]; then
    echo "Building Eclipse OCL CLI..."
    "${ROOT_DIR}/scripts/build-eclipse-ocl-cli.sh"
  fi
fi

if [[ ! -f "${ECLIPSE_OCL_JAR}" ]]; then
  echo "ECLIPSE_OCL_JAR not found: ${ECLIPSE_OCL_JAR}" >&2
  exit 1
fi

if [[ "${ITERATIONS}" -lt 1 ]]; then
  echo "ITERATIONS must be >= 1" >&2
  exit 1
fi
if [[ "${WARMUP}" -lt 0 ]]; then
  echo "WARMUP must be >= 0" >&2
  exit 1
fi

if [[ -z "${OCL_EVAL_BIN}" ]]; then
  echo "Building ocl_eval (release)..."
  cargo build -p ocl --release --bin ocl_eval
  OCL_EVAL_BIN="${ROOT_DIR}/target/release/ocl_eval"
fi

if [[ ! -x "${OCL_EVAL_BIN}" ]]; then
  echo "OCL_EVAL_BIN not executable: ${OCL_EVAL_BIN}" >&2
  exit 1
fi

measure_cmd() {
  local output
  if ! output=$( { /usr/bin/time -p "$@" >/dev/null; } 2>&1 ); then
    echo "Command failed: $*" >&2
    echo "${output}" >&2
    return 1
  fi
  local real
  real=$(echo "${output}" | awk '/^real/ {print $2}')
  if [[ -z "${real}" ]]; then
    echo "Failed to parse timing output:" >&2
    echo "${output}" >&2
    return 1
  fi
  printf "%s" "${real}"
}

compare_expr() {
  local expr="$1"
  if [[ "${WARMUP}" -gt 0 ]]; then
    "${OCL_EVAL_BIN}" --iterations "${WARMUP}" --quiet "${expr}" >/dev/null
    java -jar "${ECLIPSE_OCL_JAR}" eval --iterations "${WARMUP}" --quiet "${expr}" >/dev/null
  fi
  local rust_total
  rust_total=$(measure_cmd "${OCL_EVAL_BIN}" --iterations "${ITERATIONS}" --quiet "${expr}")
  local rust_avg
  rust_avg=$(awk -v t="${rust_total}" -v n="${ITERATIONS}" 'BEGIN {printf "%.6f", t / n}')

  local eclipse_total
  eclipse_total=$(measure_cmd java -jar "${ECLIPSE_OCL_JAR}" eval --iterations "${ITERATIONS}" --quiet "${expr}")
  local eclipse_avg
  eclipse_avg=$(awk -v t="${eclipse_total}" -v n="${ITERATIONS}" 'BEGIN {printf "%.6f", t / n}')

  local ratio
  ratio=$(awk -v r="${rust_avg}" -v e="${eclipse_avg}" 'BEGIN {printf "%.3f", r / e}')

  printf "Expression: %s\n" "${expr}"
  printf "  rust avg: %s s\n" "${rust_avg}"
  printf "  eclipse avg: %s s\n" "${eclipse_avg}"
  printf "  ratio: %s\n" "${ratio}"

  local limit
  limit=$(awk -v e="${eclipse_avg}" -v t="${PERF_TOLERANCE}" 'BEGIN {printf "%.6f", e * (1 + t)}')
  local slower
  slower=$(awk -v r="${rust_avg}" -v l="${limit}" 'BEGIN {print (r > l) ? 1 : 0}')
  if [[ "${slower}" -eq 1 ]]; then
    echo "  status: FAIL (Rust slower than Eclipse OCL)"
    return 1
  fi
  echo "  status: OK"
  return 0
}

failures=0
while IFS= read -r line; do
  line=$(echo "${line}" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')
  [[ -z "${line}" ]] && continue
  [[ "${line}" == \#* ]] && continue
  if ! compare_expr "${line}"; then
    failures=$((failures + 1))
  fi
  echo "--"
done < "${EXPRESSIONS_FILE}"

if [[ "${failures}" -gt 0 ]]; then
  echo "Performance check failed: ${failures} expression(s) slower than Eclipse OCL." >&2
  exit 1
fi

echo "Performance check passed."
