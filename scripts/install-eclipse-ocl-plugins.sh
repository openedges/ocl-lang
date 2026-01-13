#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

DEFAULT_ECLIPSE_APP="${ROOT_DIR}/tools/Eclipse.app"

ECLIPSE_APP="${ECLIPSE_APP:-${DEFAULT_ECLIPSE_APP}}"
ECLIPSE_HOME="${ECLIPSE_HOME:-}"
ECLIPSE_BIN="${ECLIPSE_BIN:-}"

OCL_REPO="${ECLIPSE_OCL_REPO:-https://download.eclipse.org/modeling/mdt/ocl/updates/releases/latest}"
RELEASE_REPO="${ECLIPSE_RELEASE_REPO:-https://download.eclipse.org/releases/latest}"
EXTRA_REPOS="${ECLIPSE_EXTRA_REPOS:-}"

IUS="${ECLIPSE_OCL_IUS:-org.eclipse.ocl.examples.feature.group}"

usage() {
  echo "Usage: $0 [options]" >&2
  echo "Options:" >&2
  echo "  --eclipse-app PATH     Eclipse .app directory (default: ${DEFAULT_ECLIPSE_APP})" >&2
  echo "  --eclipse-home PATH    Eclipse install root containing plugins/" >&2
  echo "  --eclipse-bin PATH     Eclipse launcher binary (overrides auto-detect)" >&2
  echo "  --ocl-repo URL         OCL update site (default: ${OCL_REPO})" >&2
  echo "  --release-repo URL     Eclipse release repo (default: ${RELEASE_REPO})" >&2
  echo "  --extra-repo URL       Additional repo (repeatable or comma-separated)" >&2
  echo "  --iu IU[,IU...]        Installable units (default: ${IUS})" >&2
  echo "  -h, --help             Show this help message" >&2
  echo "Env overrides: ECLIPSE_APP, ECLIPSE_HOME, ECLIPSE_BIN, ECLIPSE_OCL_REPO," >&2
  echo "  ECLIPSE_RELEASE_REPO, ECLIPSE_EXTRA_REPOS, ECLIPSE_OCL_IUS" >&2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --eclipse-app)
      ECLIPSE_APP="${2:-}"
      shift 2
      ;;
    --eclipse-home)
      ECLIPSE_HOME="${2:-}"
      shift 2
      ;;
    --eclipse-bin)
      ECLIPSE_BIN="${2:-}"
      shift 2
      ;;
    --ocl-repo)
      OCL_REPO="${2:-}"
      shift 2
      ;;
    --release-repo)
      RELEASE_REPO="${2:-}"
      shift 2
      ;;
    --extra-repo)
      if [[ -n "${2:-}" ]]; then
        if [[ -z "${EXTRA_REPOS}" ]]; then
          EXTRA_REPOS="${2}"
        else
          EXTRA_REPOS="${EXTRA_REPOS},${2}"
        fi
      fi
      shift 2
      ;;
    --iu)
      IUS="${2:-}"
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

if [[ -z "${ECLIPSE_HOME}" ]]; then
  if [[ -d "${ECLIPSE_APP}/Contents/Eclipse" ]]; then
    ECLIPSE_HOME="${ECLIPSE_APP}/Contents/Eclipse"
    if [[ -z "${ECLIPSE_BIN}" ]]; then
      ECLIPSE_BIN="${ECLIPSE_APP}/Contents/MacOS/eclipse"
    fi
  elif [[ -d "${ECLIPSE_APP}/plugins" ]]; then
    ECLIPSE_HOME="${ECLIPSE_APP}"
  fi
fi

if [[ -z "${ECLIPSE_BIN}" ]]; then
  if [[ -n "${ECLIPSE_HOME}" && -x "${ECLIPSE_HOME}/eclipse" ]]; then
    ECLIPSE_BIN="${ECLIPSE_HOME}/eclipse"
  elif [[ -n "${ECLIPSE_HOME}" && -x "${ECLIPSE_HOME}/../MacOS/eclipse" ]]; then
    ECLIPSE_BIN="${ECLIPSE_HOME}/../MacOS/eclipse"
  fi
fi

if [[ -z "${ECLIPSE_HOME}" ]]; then
  echo "ECLIPSE_HOME not set and no Eclipse install detected." >&2
  usage
  exit 1
fi

if [[ ! -d "${ECLIPSE_HOME}" ]]; then
  echo "Eclipse home not found: ${ECLIPSE_HOME}" >&2
  exit 1
fi

if [[ -z "${ECLIPSE_BIN}" || ! -x "${ECLIPSE_BIN}" ]]; then
  echo "Eclipse launcher not found or not executable: ${ECLIPSE_BIN}" >&2
  exit 1
fi

if [[ -z "${IUS}" ]]; then
  echo "No installable units provided." >&2
  exit 1
fi

repos=()
if [[ -n "${OCL_REPO}" ]]; then
  repos+=("${OCL_REPO}")
fi
if [[ -n "${RELEASE_REPO}" ]]; then
  repos+=("${RELEASE_REPO}")
fi
if [[ -n "${EXTRA_REPOS}" ]]; then
  IFS=',' read -r -a extra_repo_list <<< "${EXTRA_REPOS}"
  for repo in "${extra_repo_list[@]}"; do
    if [[ -n "${repo}" ]]; then
      repos+=("${repo}")
    fi
  done
fi

if [[ "${#repos[@]}" -eq 0 ]]; then
  echo "No repositories configured for installation." >&2
  exit 1
fi

repo_csv="$(IFS=','; echo "${repos[*]}")"

"${ECLIPSE_BIN}" -nosplash \
  -application org.eclipse.equinox.p2.director \
  -repository "${repo_csv}" \
  -installIU "${IUS}" \
  -destination "${ECLIPSE_HOME}" \
  -bundlepool "${ECLIPSE_HOME}" \
  -profile SDKProfile \
  -profileProperties org.eclipse.update.install.features=true

plugins_dir="${ECLIPSE_HOME}/plugins"
if [[ ! -d "${plugins_dir}" ]]; then
  echo "Plugins directory not found after install: ${plugins_dir}" >&2
  exit 1
fi

shopt -s nullglob
standalone_matches=("${plugins_dir}/org.eclipse.ocl.examples.standalone_"*)
shopt -u nullglob

if [[ "${#standalone_matches[@]}" -eq 0 ]]; then
  echo "Standalone plugin not found in ${plugins_dir}." >&2
  echo "Expected org.eclipse.ocl.examples.standalone_* after installing ${IUS}." >&2
  exit 1
fi

echo "Installed Eclipse OCL plugins into ${ECLIPSE_HOME}"
echo "Plugins directory: ${plugins_dir}"
