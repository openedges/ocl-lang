#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

export ECLIPSE_OCL_TESTS="${ROOT_DIR}/tools/eclipse-ocl-tests"

DEFAULT_ECLIPSE_HOME="${ROOT_DIR}/tools/Eclipse.app/Contents/Eclipse"
if [[ -z "${ECLIPSE_HOME:-}" && -d "${DEFAULT_ECLIPSE_HOME}/plugins" ]]; then
  export ECLIPSE_HOME="${DEFAULT_ECLIPSE_HOME}"
fi
if [[ -z "${ECLIPSE_OCL_HOME:-}" && -n "${ECLIPSE_HOME:-}" ]]; then
  export ECLIPSE_OCL_HOME="${ECLIPSE_HOME}"
fi
if [[ -z "${ECLIPSE_OCL_PLUGINS:-}" ]]; then
  if [[ -n "${ECLIPSE_HOME:-}" && -d "${ECLIPSE_HOME}/plugins" ]]; then
    export ECLIPSE_OCL_PLUGINS="${ECLIPSE_HOME}/plugins"
  elif [[ -n "${ECLIPSE_OCL_HOME:-}" && -d "${ECLIPSE_OCL_HOME}/plugins" ]]; then
    export ECLIPSE_OCL_PLUGINS="${ECLIPSE_OCL_HOME}/plugins"
  fi
fi
