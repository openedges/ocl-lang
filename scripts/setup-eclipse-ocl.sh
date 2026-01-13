#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

TESTS_DIR="${ECLIPSE_OCL_TESTS_DIR:-${ROOT_DIR}/tools/eclipse-ocl-tests}"
CLI_DIR="${ECLIPSE_OCL_CLI_DIR:-${ROOT_DIR}/tools/eclipse-ocl-cli}"

DEFAULT_TESTS_REPO="https://github.com/eclipse-ocl/org.eclipse.ocl.git"
DEFAULT_CLI_REPO="https://github.com/eclipse/ocl-cli.git"

TESTS_REPO_EXPLICIT=0
CLI_REPO_EXPLICIT=0

if [[ -n "${ECLIPSE_OCL_TESTS_REPO:-}" ]]; then
  TESTS_REPO_EXPLICIT=1
fi
if [[ -n "${ECLIPSE_OCL_CLI_REPO:-}" ]]; then
  CLI_REPO_EXPLICIT=1
fi

TESTS_REPO="${ECLIPSE_OCL_TESTS_REPO:-${DEFAULT_TESTS_REPO}}"
CLI_REPO="${ECLIPSE_OCL_CLI_REPO:-${DEFAULT_CLI_REPO}}"

TESTS_REF="${ECLIPSE_OCL_TESTS_REF:-}"
CLI_REF="${ECLIPSE_OCL_CLI_REF:-}"

CLONE_DEPTH="${ECLIPSE_OCL_CLONE_DEPTH:-1}"
CLONE_OPTS="${ECLIPSE_OCL_CLONE_OPTS:-}"

IMPORT_FIXTURES=0
BUILD_CLI=0
CLEAN_IMPORT=0
SKIP_TESTS=0
SKIP_CLI=0
UPDATE_REPOS=0
PRINT_ENV=0

usage() {
  echo "Usage: $0 [options]" >&2
  echo "Options:" >&2
  echo "  --tests-repo URL       Eclipse OCL tests repo (default: ${DEFAULT_TESTS_REPO})" >&2
  echo "  --tests-dir PATH       Checkout directory (default: ${TESTS_DIR})" >&2
  echo "  --tests-ref REF        Checkout ref/branch/tag for tests" >&2
  echo "  --cli-repo URL         Eclipse OCL CLI repo (default: ${DEFAULT_CLI_REPO})" >&2
  echo "  --cli-dir PATH         Checkout directory (default: ${CLI_DIR})" >&2
  echo "  --cli-ref REF          Checkout ref/branch/tag for CLI" >&2
  echo "  --depth N              Git clone depth (default: ${CLONE_DEPTH}, 0 = full)" >&2
  echo "  --update               Fetch/pull if repos already exist" >&2
  echo "  --import               Run import-eclipse-tests.sh after checkout" >&2
  echo "  --clean                Use --clean when importing fixtures" >&2
  echo "  --build                Run build-eclipse-ocl-cli.sh after checkout" >&2
  echo "  --all                  Run --import and --build" >&2
  echo "  --skip-tests            Skip tests repo checkout" >&2
  echo "  --skip-cli              Skip CLI repo checkout" >&2
  echo "  --print-env            Print export lines for common env vars" >&2
  echo "  -h, --help             Show this help message" >&2
  echo "Env overrides:" >&2
  echo "  ECLIPSE_OCL_TESTS_DIR, ECLIPSE_OCL_CLI_DIR" >&2
  echo "  ECLIPSE_OCL_TESTS_REPO, ECLIPSE_OCL_CLI_REPO" >&2
  echo "  ECLIPSE_OCL_TESTS_REF, ECLIPSE_OCL_CLI_REF" >&2
  echo "  ECLIPSE_OCL_CLONE_DEPTH, ECLIPSE_OCL_CLONE_OPTS" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tests-repo)
      TESTS_REPO="${2:-}"
      TESTS_REPO_EXPLICIT=1
      shift 2
      ;;
    --tests-dir)
      TESTS_DIR="${2:-}"
      shift 2
      ;;
    --tests-ref)
      TESTS_REF="${2:-}"
      shift 2
      ;;
    --cli-repo)
      CLI_REPO="${2:-}"
      CLI_REPO_EXPLICIT=1
      shift 2
      ;;
    --cli-dir)
      CLI_DIR="${2:-}"
      shift 2
      ;;
    --cli-ref)
      CLI_REF="${2:-}"
      shift 2
      ;;
    --depth)
      CLONE_DEPTH="${2:-}"
      shift 2
      ;;
    --update)
      UPDATE_REPOS=1
      shift
      ;;
    --import)
      IMPORT_FIXTURES=1
      shift
      ;;
    --clean)
      CLEAN_IMPORT=1
      shift
      ;;
    --build)
      BUILD_CLI=1
      shift
      ;;
    --all)
      IMPORT_FIXTURES=1
      BUILD_CLI=1
      shift
      ;;
    --skip-tests)
      SKIP_TESTS=1
      shift
      ;;
    --skip-cli)
      SKIP_CLI=1
      shift
      ;;
    --print-env)
      PRINT_ENV=1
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

clone_repo() {
  local label="$1"
  local dir="$2"
  local ref="$3"
  shift 3
  local repos=("$@")

  if [[ -d "${dir}" && ! -d "${dir}/.git" ]]; then
    echo "${label} directory exists but is not a git repo: ${dir}" >&2
    exit 1
  fi

  if [[ -d "${dir}/.git" ]]; then
    if ! git -C "${dir}" rev-parse --verify HEAD >/dev/null 2>&1; then
      echo "${label} repo has no commits, recloning: ${dir}"
      rm -rf "${dir}"
    else
      echo "${label} repo already present: ${dir}"
      if [[ "${UPDATE_REPOS}" -eq 1 ]]; then
        git -C "${dir}" fetch --tags
        git -C "${dir}" pull --ff-only
      fi
    fi
  fi

  if [[ ! -d "${dir}/.git" ]]; then
    mkdir -p "$(dirname "${dir}")"
    clone_args=()
    if [[ "${CLONE_DEPTH}" != "0" ]]; then
      clone_args+=(--depth "${CLONE_DEPTH}")
    fi
    if [[ -n "${CLONE_OPTS}" ]]; then
      read -r -a extra_args <<< "${CLONE_OPTS}"
      clone_args+=("${extra_args[@]}")
    fi
    for repo in "${repos[@]}"; do
      if [[ -z "${repo}" ]]; then
        continue
      fi
      echo "Cloning ${label} from ${repo}..."
      if git clone "${clone_args[@]}" "${repo}" "${dir}"; then
        break
      fi
      rm -rf "${dir}"
    done
    if [[ ! -d "${dir}/.git" ]]; then
      echo "Failed to clone ${label} from any candidate repo." >&2
      exit 1
    fi
  fi

  if [[ -n "${ref}" ]]; then
    git -C "${dir}" fetch --tags
    git -C "${dir}" checkout "${ref}"
  fi
}

if [[ "${SKIP_TESTS}" -eq 0 ]]; then
  if [[ -z "${TESTS_REPO}" ]]; then
    echo "tests repo URL is empty (use --tests-repo or ECLIPSE_OCL_TESTS_REPO)" >&2
    exit 1
  fi
  if [[ "${TESTS_REPO_EXPLICIT}" -eq 1 ]]; then
    clone_repo "Eclipse OCL tests" "${TESTS_DIR}" "${TESTS_REF}" "${TESTS_REPO}"
  else
    clone_repo "Eclipse OCL tests" "${TESTS_DIR}" "${TESTS_REF}" \
      "${TESTS_REPO}" \
      "https://github.com/eclipse/ocl" \
      "https://github.com/eclipse-ocl/ocl.git" \
      "https://github.com/eclipse-ocl/ocl" \
      "https://github.com/eclipse-ocl/org.eclipse.ocl.git" \
      "https://github.com/eclipse-ocl/org.eclipse.ocl" \
      "https://github.com/eclipse/org.eclipse.ocl.git" \
      "https://github.com/eclipse/org.eclipse.ocl" \
      "https://git.eclipse.org/r/ocl/org.eclipse.ocl.git" \
      "https://git.eclipse.org/c/ocl/org.eclipse.ocl.git"
  fi
fi

if [[ "${SKIP_CLI}" -eq 0 ]]; then
  if [[ -z "${CLI_REPO}" ]]; then
    echo "CLI repo URL is empty (use --cli-repo or ECLIPSE_OCL_CLI_REPO)" >&2
    exit 1
  fi
  if [[ "${CLI_REPO_EXPLICIT}" -eq 1 ]]; then
    clone_repo "Eclipse OCL CLI" "${CLI_DIR}" "${CLI_REF}" "${CLI_REPO}"
  else
    clone_repo "Eclipse OCL CLI" "${CLI_DIR}" "${CLI_REF}" \
      "${CLI_REPO}" \
      "https://github.com/eclipse/ocl-cli" \
      "https://github.com/eclipse-ocl/ocl-cli.git" \
      "https://github.com/eclipse-ocl/ocl-cli" \
      "https://github.com/eclipse-ocl/org.eclipse.ocl.cli.git" \
      "https://github.com/eclipse-ocl/org.eclipse.ocl.cli" \
      "https://github.com/eclipse/org.eclipse.ocl.cli.git" \
      "https://github.com/eclipse/org.eclipse.ocl.cli"
  fi
fi

if [[ "${IMPORT_FIXTURES}" -eq 1 ]]; then
  if [[ ! -d "${TESTS_DIR}" ]]; then
    echo "Tests checkout not found for import: ${TESTS_DIR}" >&2
    exit 1
  fi
  if [[ "${CLEAN_IMPORT}" -eq 1 ]]; then
    ./scripts/import-eclipse-tests.sh --source "${TESTS_DIR}" --clean
  else
    ./scripts/import-eclipse-tests.sh --source "${TESTS_DIR}"
  fi
fi

if [[ "${BUILD_CLI}" -eq 1 ]]; then
  if [[ ! -d "${CLI_DIR}" ]]; then
    echo "CLI checkout not found for build: ${CLI_DIR}" >&2
    exit 1
  fi
  ECLIPSE_OCL_CLI_DIR="${CLI_DIR}" ./scripts/build-eclipse-ocl-cli.sh
fi

if [[ "${PRINT_ENV}" -eq 1 ]]; then
  echo "export ECLIPSE_OCL_TESTS=\"${TESTS_DIR}\""
  echo "export ECLIPSE_OCL_CLI_DIR=\"${CLI_DIR}\""
  echo "export ECLIPSE_OCL_JAR=\"${CLI_DIR}/target/eclipse-ocl-cli.jar\""
fi
