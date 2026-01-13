#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CLI_DIR="${ECLIPSE_OCL_CLI_DIR:-${ROOT_DIR}/tools/eclipse-ocl-cli}"

MVN_FLAGS="${MVN_FLAGS:-}"
if [[ "${MAVEN_OFFLINE:-}" == "1" ]]; then
  MVN_FLAGS="${MVN_FLAGS} -o"
fi

if [[ ! -d "${CLI_DIR}" ]]; then
  echo "Eclipse OCL CLI source not found: ${CLI_DIR}" >&2
  exit 1
fi

if ! command -v mvn >/dev/null 2>&1; then
  echo "mvn not found. Install Maven or set MAVEN_OFFLINE=1 with a local repo." >&2
  exit 1
fi

mvn ${MVN_FLAGS} -f "${CLI_DIR}/pom.xml" -q package
echo "${CLI_DIR}/target/eclipse-ocl-cli.jar"
