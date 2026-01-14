#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

PLUGINS_DIR="${ECLIPSE_OCL_PLUGINS:-}"
JAVA_BIN="${JAVA_BIN:-java}"
JAVA_OPTS="${JAVA_OPTS:-}"
QUERY=""
ARGS=()
CLASSPATH="${ECLIPSE_OCL_CLASSPATH:-}"
DEFAULT_ECLIPSE_HOME="${ROOT_DIR}/tools/Eclipse.app/Contents/Eclipse"

usage() {
  echo "Usage: $0 [--plugins PATH] [--query EXPR] [--] [standalone args...]" >&2
  echo "Env overrides: ECLIPSE_OCL_PLUGINS, ECLIPSE_OCL_CLASSPATH, ECLIPSE_HOME, ECLIPSE_OCL_HOME, JAVA_BIN, JAVA_OPTS" >&2
  echo "Examples:" >&2
  echo "  $0 --plugins /path/to/eclipse/plugins --query \"2+3\"" >&2
  echo "  $0 --plugins /path/to/eclipse/plugins execute -query \"2+3\"" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --plugins)
      PLUGINS_DIR="${2:-}"
      shift 2
      ;;
    --query)
      QUERY="${2:-}"
      shift 2
      ;;
    --)
      shift
      ARGS+=("$@")
      break
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      ARGS+=("$1")
      shift
      ;;
  esac
done

if [[ -z "${PLUGINS_DIR}" ]]; then
  if [[ -z "${ECLIPSE_HOME:-}" && -d "${DEFAULT_ECLIPSE_HOME}/plugins" ]]; then
    ECLIPSE_HOME="${DEFAULT_ECLIPSE_HOME}"
  fi
  if [[ -n "${ECLIPSE_HOME:-}" ]]; then
    PLUGINS_DIR="${ECLIPSE_HOME}/plugins"
  elif [[ -n "${ECLIPSE_OCL_HOME:-}" ]]; then
    PLUGINS_DIR="${ECLIPSE_OCL_HOME}/plugins"
  fi
fi

if [[ -z "${PLUGINS_DIR}" ]]; then
  echo "Missing plugins directory. Use --plugins or set ECLIPSE_HOME/ECLIPSE_OCL_PLUGINS." >&2
  usage
  exit 1
fi

if [[ ! -d "${PLUGINS_DIR}" ]]; then
  echo "Plugins directory not found: ${PLUGINS_DIR}" >&2
  exit 1
fi

if [[ -n "${QUERY}" ]]; then
  ARGS=(execute -query "${QUERY}")
elif [[ "${#ARGS[@]}" -eq 0 ]]; then
  ARGS=(help)
fi

if [[ -z "${CLASSPATH}" ]]; then
  CLASSPATH="$("${ROOT_DIR}/scripts/eclipse-ocl-classpath.sh" --plugins "${PLUGINS_DIR}")"
fi

"${JAVA_BIN}" ${JAVA_OPTS} -classpath "${CLASSPATH}" \
  org.eclipse.ocl.examples.standalone.StandaloneApplication "${ARGS[@]}"
