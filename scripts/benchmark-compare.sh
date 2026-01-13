#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
EXPRESSIONS_FILE=${EXPRESSIONS_FILE:-"${ROOT_DIR}/benchmarks/expressions.txt"}
DEFAULT_ECLIPSE_OCL_JAR="${ROOT_DIR}/tools/eclipse-ocl-cli/target/eclipse-ocl-cli.jar"
ECLIPSE_OCL_JAR=${ECLIPSE_OCL_JAR:-${DEFAULT_ECLIPSE_OCL_JAR}}
ECLIPSE_OCL_MODE=${ECLIPSE_OCL_MODE:-auto}
ECLIPSE_OCL_PLUGINS=${ECLIPSE_OCL_PLUGINS:-}
ECLIPSE_OCL_CLASSPATH=${ECLIPSE_OCL_CLASSPATH:-}
ECLIPSE_OCL_OUTPUT=${ECLIPSE_OCL_OUTPUT:-}
OCL_EVAL_BIN=${OCL_EVAL_BIN:-}
JAVA_BIN=${JAVA_BIN:-java}
JAVA_OPTS=${JAVA_OPTS:-}
ITERATIONS=${ITERATIONS:-50}
WARMUP=${WARMUP:-1}
PERF_TOLERANCE=${PERF_TOLERANCE:-0}
REPEATS=${REPEATS:-3}
SLEEP_BETWEEN=${SLEEP_BETWEEN:-0}
SLEEP_BETWEEN_EXPR=${SLEEP_BETWEEN_EXPR:-0}
EXPR_FILTER=${EXPR_FILTER:-}
EXPR_LIMIT=${EXPR_LIMIT:-0}
TIME_BIN=${TIME_BIN:-}
LIST_ONLY=0

usage() {
  echo "Usage: $0 [--expressions PATH] [--expr-filter STR] [--expr-limit N] [--list]" >&2
  echo "         [--iterations N] [--warmup N] [--repeats N] [--perf-tolerance N]" >&2
  echo "         [--sleep-between SEC] [--sleep-between-expr SEC] [--eclipse-jar PATH]" >&2
  echo "         [--eclipse-mode MODE] [--plugins PATH] [--eclipse-output PATH]" >&2
  echo "         (MODE: auto|jar|plugins)" >&2
  echo "         [--ocl-eval-bin PATH] [--time-bin PATH] [--java-bin PATH] [--java-opts STR]" >&2
  echo "  --list prints the selected expressions and exits." >&2
  echo "Environment overrides: EXPRESSIONS_FILE, EXPR_FILTER, EXPR_LIMIT, ECLIPSE_OCL_JAR, ECLIPSE_OCL_MODE," >&2
  echo "  ECLIPSE_OCL_PLUGINS, ECLIPSE_OCL_CLASSPATH, ECLIPSE_OCL_OUTPUT, ECLIPSE_HOME, ECLIPSE_OCL_HOME, OCL_EVAL_BIN," >&2
  echo "  ITERATIONS, WARMUP, REPEATS, PERF_TOLERANCE, SLEEP_BETWEEN, SLEEP_BETWEEN_EXPR," >&2
  echo "  TIME_BIN, JAVA_BIN, JAVA_OPTS" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --expressions)
      EXPRESSIONS_FILE="${2:-}"
      if [[ -z "${EXPRESSIONS_FILE}" ]]; then
        echo "missing value for --expressions" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --expr-filter)
      EXPR_FILTER="${2:-}"
      if [[ -z "${EXPR_FILTER}" ]]; then
        echo "missing value for --expr-filter" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --expr-limit)
      EXPR_LIMIT="${2:-}"
      if [[ -z "${EXPR_LIMIT}" ]]; then
        echo "missing value for --expr-limit" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --iterations)
      ITERATIONS="${2:-}"
      if [[ -z "${ITERATIONS}" ]]; then
        echo "missing value for --iterations" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --warmup)
      WARMUP="${2:-}"
      if [[ -z "${WARMUP}" ]]; then
        echo "missing value for --warmup" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --repeats)
      REPEATS="${2:-}"
      if [[ -z "${REPEATS}" ]]; then
        echo "missing value for --repeats" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --perf-tolerance)
      PERF_TOLERANCE="${2:-}"
      if [[ -z "${PERF_TOLERANCE}" ]]; then
        echo "missing value for --perf-tolerance" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --sleep-between)
      SLEEP_BETWEEN="${2:-}"
      if [[ -z "${SLEEP_BETWEEN}" ]]; then
        echo "missing value for --sleep-between" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --sleep-between-expr)
      SLEEP_BETWEEN_EXPR="${2:-}"
      if [[ -z "${SLEEP_BETWEEN_EXPR}" ]]; then
        echo "missing value for --sleep-between-expr" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --eclipse-jar)
      ECLIPSE_OCL_JAR="${2:-}"
      if [[ -z "${ECLIPSE_OCL_JAR}" ]]; then
        echo "missing value for --eclipse-jar" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --eclipse-mode)
      ECLIPSE_OCL_MODE="${2:-}"
      if [[ -z "${ECLIPSE_OCL_MODE}" ]]; then
        echo "missing value for --eclipse-mode" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --plugins)
      ECLIPSE_OCL_PLUGINS="${2:-}"
      if [[ -z "${ECLIPSE_OCL_PLUGINS}" ]]; then
        echo "missing value for --plugins" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --eclipse-output)
      ECLIPSE_OCL_OUTPUT="${2:-}"
      if [[ -z "${ECLIPSE_OCL_OUTPUT}" ]]; then
        echo "missing value for --eclipse-output" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --ocl-eval-bin)
      OCL_EVAL_BIN="${2:-}"
      if [[ -z "${OCL_EVAL_BIN}" ]]; then
        echo "missing value for --ocl-eval-bin" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --time-bin)
      TIME_BIN="${2:-}"
      if [[ -z "${TIME_BIN}" ]]; then
        echo "missing value for --time-bin" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --java-bin)
      JAVA_BIN="${2:-}"
      if [[ -z "${JAVA_BIN}" ]]; then
        echo "missing value for --java-bin" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --java-opts)
      JAVA_OPTS="${2:-}"
      if [[ -z "${JAVA_OPTS}" ]]; then
        echo "missing value for --java-opts" >&2
        usage
        exit 1
      fi
      shift 2
      ;;
    --list)
      LIST_ONLY=1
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

if [[ -z "${TIME_BIN}" ]]; then
  if [[ -x "/usr/bin/time" ]]; then
    TIME_BIN="/usr/bin/time"
  else
    candidate="$(command -v time 2>/dev/null || true)"
    if [[ -n "${candidate}" && -x "${candidate}" ]]; then
      TIME_BIN="${candidate}"
    fi
  fi
fi

if [[ ! -f "${EXPRESSIONS_FILE}" ]]; then
  echo "Missing expressions file: ${EXPRESSIONS_FILE}" >&2
  exit 1
fi

if [[ ! "${EXPR_LIMIT}" =~ ^[0-9]+$ ]]; then
  echo "EXPR_LIMIT must be a non-negative integer." >&2
  exit 1
fi

selected_expressions=()
count=0
while IFS= read -r line; do
  line=$(echo "${line}" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')
  [[ -z "${line}" ]] && continue
  [[ "${line}" == \#* ]] && continue
  if [[ -n "${EXPR_FILTER}" && "${line}" != *"${EXPR_FILTER}"* ]]; then
    continue
  fi
  selected_expressions+=("${line}")
  count=$((count + 1))
  if [[ "${EXPR_LIMIT}" -gt 0 && "${count}" -ge "${EXPR_LIMIT}" ]]; then
    break
  fi
done < "${EXPRESSIONS_FILE}"

if [[ "${count}" -eq 0 ]]; then
  echo "No expressions matched selection." >&2
  exit 1
fi

if [[ "${LIST_ONLY}" -eq 1 ]]; then
  printf "%s\n" "${selected_expressions[@]}"
  exit 0
fi

if [[ ! "${ITERATIONS}" =~ ^[0-9]+$ ]]; then
  echo "ITERATIONS must be a positive integer" >&2
  exit 1
fi
if [[ "${ITERATIONS}" -lt 1 ]]; then
  echo "ITERATIONS must be >= 1" >&2
  exit 1
fi
if [[ ! "${WARMUP}" =~ ^[0-9]+$ ]]; then
  echo "WARMUP must be a non-negative integer" >&2
  exit 1
fi
if [[ "${WARMUP}" -lt 0 ]]; then
  echo "WARMUP must be >= 0" >&2
  exit 1
fi
if [[ ! "${REPEATS}" =~ ^[0-9]+$ ]]; then
  echo "REPEATS must be a positive integer" >&2
  exit 1
fi
if [[ "${REPEATS}" -lt 1 ]]; then
  echo "REPEATS must be >= 1" >&2
  exit 1
fi

if [[ ! "${PERF_TOLERANCE}" =~ ^[0-9]+([.][0-9]+)?$ ]]; then
  echo "PERF_TOLERANCE must be a non-negative number." >&2
  exit 1
fi

if [[ "${SLEEP_BETWEEN}" != "0" && "${SLEEP_BETWEEN}" != "0.0" ]]; then
  if [[ ! "${SLEEP_BETWEEN}" =~ ^[0-9]+([.][0-9]+)?$ ]]; then
    echo "SLEEP_BETWEEN must be a numeric duration in seconds." >&2
    exit 1
  fi
fi
if [[ "${SLEEP_BETWEEN_EXPR}" != "0" && "${SLEEP_BETWEEN_EXPR}" != "0.0" ]]; then
  if [[ ! "${SLEEP_BETWEEN_EXPR}" =~ ^[0-9]+([.][0-9]+)?$ ]]; then
    echo "SLEEP_BETWEEN_EXPR must be a numeric duration in seconds." >&2
    exit 1
  fi
fi

resolve_plugins_dir() {
  local dir="${ECLIPSE_OCL_PLUGINS}"
  if [[ -z "${dir}" && -n "${ECLIPSE_HOME:-}" ]]; then
    dir="${ECLIPSE_HOME}/plugins"
  elif [[ -z "${dir}" && -n "${ECLIPSE_OCL_HOME:-}" ]]; then
    dir="${ECLIPSE_OCL_HOME}/plugins"
  fi
  if [[ -n "${dir}" && ! -d "${dir}" ]]; then
    echo "Eclipse plugins directory not found: ${dir}" >&2
    exit 1
  fi
  printf "%s" "${dir}"
}

resolve_output_file() {
  if [[ -n "${ECLIPSE_OCL_OUTPUT}" ]]; then
    printf "%s" "${ECLIPSE_OCL_OUTPUT}"
    return
  fi
  mkdir -p "${ROOT_DIR}/target"
  printf "%s" "${ROOT_DIR}/target/eclipse-ocl-output.txt"
}

ECLIPSE_OCL_PLUGINS_DIR="$(resolve_plugins_dir)"
ECLIPSE_OCL_OUTPUT_FILE="$(resolve_output_file)"

if [[ "${ECLIPSE_OCL_MODE}" != "auto" && "${ECLIPSE_OCL_MODE}" != "jar" && "${ECLIPSE_OCL_MODE}" != "plugins" ]]; then
  echo "ECLIPSE_OCL_MODE must be 'auto', 'jar', or 'plugins'." >&2
  exit 1
fi

ECLIPSE_MODE="${ECLIPSE_OCL_MODE}"
if [[ "${ECLIPSE_MODE}" == "auto" ]]; then
  if [[ -f "${ECLIPSE_OCL_JAR}" ]]; then
    ECLIPSE_MODE="jar"
  elif [[ -n "${ECLIPSE_OCL_PLUGINS_DIR}" ]]; then
    ECLIPSE_MODE="plugins"
  elif [[ "${ECLIPSE_OCL_JAR}" == "${DEFAULT_ECLIPSE_OCL_JAR}" && -d "${ROOT_DIR}/tools/eclipse-ocl-cli" ]]; then
    echo "Building Eclipse OCL CLI..."
    "${ROOT_DIR}/scripts/build-eclipse-ocl-cli.sh"
    if [[ -f "${ECLIPSE_OCL_JAR}" ]]; then
      ECLIPSE_MODE="jar"
    fi
  fi
fi

if [[ "${ECLIPSE_MODE}" == "jar" ]]; then
  if [[ ! -f "${ECLIPSE_OCL_JAR}" ]]; then
    if [[ "${ECLIPSE_OCL_JAR}" == "${DEFAULT_ECLIPSE_OCL_JAR}" && -d "${ROOT_DIR}/tools/eclipse-ocl-cli" ]]; then
      echo "Building Eclipse OCL CLI..."
      "${ROOT_DIR}/scripts/build-eclipse-ocl-cli.sh"
    fi
  fi

  if [[ ! -f "${ECLIPSE_OCL_JAR}" ]]; then
    echo "ECLIPSE_OCL_JAR not found: ${ECLIPSE_OCL_JAR}" >&2
    exit 1
  fi
elif [[ "${ECLIPSE_MODE}" == "plugins" ]]; then
  if [[ -z "${ECLIPSE_OCL_PLUGINS_DIR}" ]]; then
    echo "Eclipse plugins directory not set. Use --plugins or ECLIPSE_HOME." >&2
    exit 1
  fi
  if [[ -z "${ECLIPSE_OCL_CLASSPATH}" ]]; then
    ECLIPSE_OCL_CLASSPATH="$("${ROOT_DIR}/scripts/eclipse-ocl-classpath.sh" --plugins "${ECLIPSE_OCL_PLUGINS_DIR}")"
  fi
else
  echo "Unable to resolve Eclipse OCL CLI. Provide --eclipse-jar or --plugins." >&2
  exit 1
fi

if [[ -z "${JAVA_BIN}" ]]; then
  echo "JAVA_BIN is empty. Set JAVA_BIN to a Java executable." >&2
  exit 1
fi

if [[ "${JAVA_BIN}" != */* ]]; then
  if ! command -v "${JAVA_BIN}" >/dev/null 2>&1; then
    echo "java not found. Install a JDK or set JAVA_BIN." >&2
    exit 1
  fi
  JAVA_BIN="$(command -v "${JAVA_BIN}")"
elif [[ ! -x "${JAVA_BIN}" ]]; then
  echo "JAVA_BIN not executable: ${JAVA_BIN}" >&2
  exit 1
fi

if [[ -z "${TIME_BIN}" ]]; then
  echo "time binary not found. Set TIME_BIN or install /usr/bin/time." >&2
  exit 1
fi

if [[ ! -x "${TIME_BIN}" ]]; then
  echo "TIME_BIN not executable: ${TIME_BIN}" >&2
  exit 1
fi

if [[ -z "${OCL_EVAL_BIN}" ]]; then
  echo "Building ocl_eval (release)..."
  cargo build -p ocl-lang --release --bin ocl_eval
  OCL_EVAL_BIN="${ROOT_DIR}/target/release/ocl_eval"
fi

if [[ ! -x "${OCL_EVAL_BIN}" ]]; then
  echo "OCL_EVAL_BIN not executable: ${OCL_EVAL_BIN}" >&2
  exit 1
fi

JAVA_OPTS_ARR=()
if [[ -n "${JAVA_OPTS}" ]]; then
  read -r -a JAVA_OPTS_ARR <<<"${JAVA_OPTS}"
fi

ECLIPSE_CMD=()

build_eclipse_cmd() {
  local expr="$1"
  local iterations="$2"
  local -a java_cmd=("${JAVA_BIN}")
  if [[ -n "${JAVA_OPTS}" ]]; then
    java_cmd+=("${JAVA_OPTS_ARR[@]}")
  fi
  if [[ "${ECLIPSE_MODE}" == "jar" ]]; then
    ECLIPSE_CMD=(
      "${java_cmd[@]}" -jar "${ECLIPSE_OCL_JAR}"
      eval --iterations "${iterations}" --quiet "${expr}"
    )
  else
    local -a query_args=()
    local i
    for ((i = 0; i < iterations; i++)); do
      query_args+=("-query" "${expr}")
    done
    ECLIPSE_CMD=(
      "${java_cmd[@]}" -classpath "${ECLIPSE_OCL_CLASSPATH}"
      org.eclipse.ocl.examples.standalone.StandaloneApplication execute
      -exporter text -output "${ECLIPSE_OCL_OUTPUT_FILE}" -hideQuery
      "${query_args[@]}"
    )
  fi
}

measure_cmd() {
  local output
  if ! output=$( { "${TIME_BIN}" -p "$@" >/dev/null; } 2>&1 ); then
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

measure_cmd_repeat() {
  local -a samples=()
  local i
  for ((i = 0; i < REPEATS; i++)); do
    samples+=("$(measure_cmd "$@")")
    if [[ "${SLEEP_BETWEEN}" != "0" && "${SLEEP_BETWEEN}" != "0.0" ]]; then
      sleep "${SLEEP_BETWEEN}"
    fi
  done
  printf "%s\n" "${samples[@]}" | sort -n | awk -v n="${REPEATS}" '{
    values[NR] = $1
  }
  END {
    if (n % 2 == 1) {
      print values[(n + 1) / 2]
    } else {
      mid = n / 2
      print (values[mid] + values[mid + 1]) / 2
    }
  }'
}

compare_expr() {
  local expr="$1"
  if [[ "${WARMUP}" -gt 0 ]]; then
    "${OCL_EVAL_BIN}" --iterations "${WARMUP}" --quiet "${expr}" >/dev/null
    build_eclipse_cmd "${expr}" "${WARMUP}"
    "${ECLIPSE_CMD[@]}" >/dev/null
  fi
  local rust_total
  rust_total=$(measure_cmd_repeat "${OCL_EVAL_BIN}" --iterations "${ITERATIONS}" --quiet "${expr}")
  local rust_avg
  rust_avg=$(awk -v t="${rust_total}" -v n="${ITERATIONS}" 'BEGIN {printf "%.6f", t / n}')

  local eclipse_total
  build_eclipse_cmd "${expr}" "${ITERATIONS}"
  eclipse_total=$(measure_cmd_repeat "${ECLIPSE_CMD[@]}")
  local eclipse_avg
  eclipse_avg=$(awk -v t="${eclipse_total}" -v n="${ITERATIONS}" 'BEGIN {printf "%.6f", t / n}')

  local ratio
  ratio=$(awk -v r="${rust_avg}" -v e="${eclipse_avg}" 'BEGIN {printf "%.3f", r / e}')

  printf "Expression: %s\n" "${expr}"
  printf "  rust median avg: %s s\n" "${rust_avg}"
  printf "  eclipse median avg: %s s\n" "${eclipse_avg}"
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
for expr in "${selected_expressions[@]}"; do
  if ! compare_expr "${expr}"; then
    failures=$((failures + 1))
  fi
  echo "--"
  if [[ "${SLEEP_BETWEEN_EXPR}" != "0" && "${SLEEP_BETWEEN_EXPR}" != "0.0" ]]; then
    sleep "${SLEEP_BETWEEN_EXPR}"
  fi
done

if [[ "${failures}" -gt 0 ]]; then
  echo "Performance check failed: ${failures} expression(s) slower than Eclipse OCL." >&2
  exit 1
fi

echo "Performance check passed."
