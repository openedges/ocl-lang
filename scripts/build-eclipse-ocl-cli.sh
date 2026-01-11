#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CLI_DIR="${ROOT_DIR}/tools/eclipse-ocl-cli"

MVN_FLAGS=()
if [[ "${MAVEN_OFFLINE:-}" == "1" ]]; then
  MVN_FLAGS+=("-o")
fi

mvn "${MVN_FLAGS[@]}" -f "${CLI_DIR}/pom.xml" -q package
echo "${CLI_DIR}/target/eclipse-ocl-cli.jar"
