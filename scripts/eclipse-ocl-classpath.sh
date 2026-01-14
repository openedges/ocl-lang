#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

PLUGINS_DIR="${ECLIPSE_OCL_PLUGINS:-}"
DEFAULT_ECLIPSE_HOME="${ROOT_DIR}/tools/Eclipse.app/Contents/Eclipse"

usage() {
  echo "Usage: $0 [--plugins PATH]" >&2
  echo "Env overrides: ECLIPSE_OCL_PLUGINS, ECLIPSE_HOME, ECLIPSE_OCL_HOME" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --plugins)
      PLUGINS_DIR="${2:-}"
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

python3 - <<'PY' "${PLUGINS_DIR}"
import os
import re
import sys

plugins_dir = sys.argv[1]

def natural_key(text):
    parts = re.split(r'(\\d+)', text)
    key = []
    for part in parts:
        if part.isdigit():
            key.append((0, int(part)))
        else:
            key.append((1, part))
    return key

prefer_lowest = {"org.antlr.runtime"}

best = {}
for name in os.listdir(plugins_dir):
    if name.endswith('.jar'):
        base = name[:-4]
    else:
        base = name

    if '.source_' in base or base.endswith('.source'):
        continue

    if '_' not in base:
        plugin_id = base
        version = ''
    else:
        plugin_id, version = base.rsplit('_', 1)

    path = os.path.join(plugins_dir, name)
    current = best.get(plugin_id)
    if current is None:
        best[plugin_id] = (version, path)
        continue

    if plugin_id in prefer_lowest:
        if natural_key(version) < natural_key(current[0]):
            best[plugin_id] = (version, path)
    else:
        if natural_key(version) > natural_key(current[0]):
            best[plugin_id] = (version, path)

if not best:
    print(f"No plugins found in {plugins_dir}", file=sys.stderr)
    sys.exit(1)

classpath_parts = [best[key][1] for key in sorted(best.keys())]
print(':'.join(classpath_parts))
PY
