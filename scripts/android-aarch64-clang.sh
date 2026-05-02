#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# workspace root
ROOT_DIR="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

host_tag() {
  case "$(uname -s):$(uname -m)" in
    Linux:x86_64) echo "linux-x86_64" ;;
    Darwin:x86_64) echo "darwin-x86_64" ;;
    Darwin:arm64) echo "darwin-arm64" ;;
    *)
      echo "Unsupported host for Android NDK auto-detection: $(uname -s) $(uname -m)" >&2
      exit 1
      ;;
  esac
}

find_ndk_root() {
  if [[ -n "${ANDROID_NDK_HOME:-}" ]]; then
    printf '%s\n' "${ANDROID_NDK_HOME}"
    return 0
  fi
  if [[ -n "${ANDROID_NDK_ROOT:-}" ]]; then
    printf '%s\n' "${ANDROID_NDK_ROOT}"
    return 0
  fi

  local sdk_root=""
  if [[ -n "${ANDROID_HOME:-}" ]]; then
    sdk_root="${ANDROID_HOME}"
  elif [[ -n "${ANDROID_SDK_ROOT:-}" ]]; then
    sdk_root="${ANDROID_SDK_ROOT}"
  elif [[ -d "${HOME}/Android/Sdk" ]]; then
    sdk_root="${HOME}/Android/Sdk"
  fi

  if [[ -n "${sdk_root}" && -d "${sdk_root}/ndk" ]]; then
    local latest_ndk
    latest_ndk="$(find "${sdk_root}/ndk" -mindepth 1 -maxdepth 1 -type d | sort | tail -n 1)"
    if [[ -n "${latest_ndk}" ]]; then
      printf '%s\n' "${latest_ndk}"
      return 0
    fi
  fi

  echo "Android NDK not found." >&2
  echo "Set ANDROID_NDK_HOME/ANDROID_NDK_ROOT, or install the NDK under ANDROID_HOME/ndk." >&2
  echo "Workspace root: ${ROOT_DIR}" >&2
  exit 1
}

NDK_ROOT="$(find_ndk_root)"
HOST_TAG="$(host_tag)"
API_LEVEL="${ANDROID_API_LEVEL:-24}"
TOOL="${NDK_ROOT}/toolchains/llvm/prebuilt/${HOST_TAG}/bin/aarch64-linux-android${API_LEVEL}-clang"

if [[ ! -x "${TOOL}" ]]; then
  echo "Android clang not found: ${TOOL}" >&2
  echo "Set ANDROID_API_LEVEL to a valid platform level if your NDK does not provide API ${API_LEVEL}." >&2
  exit 1
fi

exec "${TOOL}" "$@"
