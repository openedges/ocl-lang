#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

export ECLIPSE_OCL_TESTS="${ROOT_DIR}/tools/eclipse-ocl-tests"
export ECLIPSE_OCL_CLI_DIR="${ROOT_DIR}/tools/eclipse-ocl-cli"
export ECLIPSE_OCL_JAR="${ECLIPSE_OCL_CLI_DIR}/target/eclipse-ocl-cli.jar"

DEFAULT_ECLIPSE_HOME="${ROOT_DIR}/tools/Eclipse.app/Contents/Eclipse"
if [[ -z "${ECLIPSE_HOME:-}" && -d "${DEFAULT_ECLIPSE_HOME}/plugins" ]]; then
  export ECLIPSE_HOME="${DEFAULT_ECLIPSE_HOME}"
fi
if [[ -z "${ECLIPSE_OCL_PLUGINS:-}" && -n "${ECLIPSE_HOME:-}" && -d "${ECLIPSE_HOME}/plugins" ]]; then
  export ECLIPSE_OCL_PLUGINS="${ECLIPSE_HOME}/plugins"
fi
