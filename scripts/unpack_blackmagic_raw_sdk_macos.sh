#!/usr/bin/env bash
set -euo pipefail

if [[ "${OSTYPE:-}" != darwin* ]]; then
  echo "error: this script is macOS-only" >&2
  exit 1
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

usage() {
  echo "usage: scripts/unpack_blackmagic_raw_sdk_macos.sh [--keep-work] [--full-sdk /path/to/dst] /path/to/Blackmagic_RAW_5.1.dmg" >&2
}

KEEP_WORK=0
FULL_SDK_DST=""

DMG_PATH=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --keep-work)
      KEEP_WORK=1
      shift
      ;;
    --full-sdk)
      FULL_SDK_DST="${2:-}"
      if [[ -z "${FULL_SDK_DST}" ]]; then
        echo "error: --full-sdk requires a destination path" >&2
        exit 1
      fi
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      DMG_PATH="$1"
      shift
      break
      ;;
  esac
done

if [[ $# -gt 0 ]]; then
  echo "error: unexpected extra arguments: $*" >&2
  usage
  exit 1
fi

if [[ -z "${DMG_PATH:-}" ]]; then
  if [[ -f "${REPO_ROOT}/Blackmagic_RAW_5.1.dmg" ]]; then
    DMG_PATH="${REPO_ROOT}/Blackmagic_RAW_5.1.dmg"
  else
    echo "error: DMG path not provided and ${REPO_ROOT}/Blackmagic_RAW_5.1.dmg not found" >&2
    usage
    exit 1
  fi
fi

if [[ ! -f "${DMG_PATH}" ]]; then
  echo "error: DMG not found: ${DMG_PATH}" >&2
  exit 1
fi

DMG_BASENAME="$(basename "${DMG_PATH}")"
DMG_ABS="$(cd "$(dirname "${DMG_PATH}")" && pwd)/${DMG_BASENAME}"

SDK_INCLUDE_DST="${REPO_ROOT}/sdk/blackmagic_raw_5_1/macos/Include"
SDK_LIBS_DST="${REPO_ROOT}/sdk/blackmagic_raw_5_1/macos/Libraries"

mkdir -p "${SDK_INCLUDE_DST}" "${SDK_LIBS_DST}"

if [[ "${KEEP_WORK}" -eq 1 ]]; then
  WORKDIR="$(mktemp -d "${REPO_ROOT}/.sdk_work.XXXXXX")"
else
  WORKDIR="$(mktemp -d -t braw_sdk_XXXXXX)"
fi
MOUNTPOINT="${WORKDIR}/mnt"
EXPANDED="${WORKDIR}/expanded"
EXTRACTED="${WORKDIR}/extracted"
DID_ATTACH=0

cleanup() {
  set +e
  if [[ "${DID_ATTACH}" -eq 1 ]]; then
    if mount | grep -q "${MOUNTPOINT}"; then
      hdiutil detach "${MOUNTPOINT}" >/dev/null 2>&1 || true
    fi
  fi
  if [[ "${KEEP_WORK}" -eq 0 ]]; then
    rm -rf "${WORKDIR}" >/dev/null 2>&1 || true
  else
    echo "kept workdir: ${WORKDIR}" >&2
  fi
}
trap cleanup EXIT

rm -rf "${EXPANDED}" "${EXTRACTED}" >/dev/null 2>&1 || true
mkdir -p "${MOUNTPOINT}" "${EXTRACTED}"

echo "Mounting DMG..." >&2
set +e
ATTACH_ERR="$(hdiutil attach -nobrowse -readonly -mountpoint "${MOUNTPOINT}" "${DMG_PATH}" 2>&1 >/dev/null)"
ATTACH_STATUS=$?
set -e

if [[ ${ATTACH_STATUS} -eq 0 ]]; then
  DID_ATTACH=1
else
  if echo "${ATTACH_ERR}" | grep -qi "Resource busy"; then
    EXISTING_MOUNTPOINT="$(COLUMNS=1000 hdiutil info | awk -v img_abs="${DMG_ABS}" -v img_base="${DMG_BASENAME}" '
      /^image-path[[:space:]]*:/ {
        inblock = (index($0, img_abs) > 0) || (index($0, img_base) > 0);
        next;
      }
      inblock && /\/Volumes\// {
        print substr($0, index($0, "/Volumes/"));
        exit;
      }
    ')"
    if [[ -z "${EXISTING_MOUNTPOINT}" ]]; then
      echo "error: DMG appears to be attached already but mount point could not be determined" >&2
      echo "hdiutil error: ${ATTACH_ERR}" >&2
      exit 1
    fi
    echo "DMG already mounted at: ${EXISTING_MOUNTPOINT}" >&2
    MOUNTPOINT="${EXISTING_MOUNTPOINT}"
    DID_ATTACH=0
  else
    echo "error: failed to mount DMG: ${DMG_PATH}" >&2
    echo "hdiutil error: ${ATTACH_ERR}" >&2
    exit 1
  fi
fi

PKG_PATH=""
BEST_SCORE=-1
while IFS= read -r -d '' f; do
  base="$(basename "$f")"
  score=0
  if echo "$base" | grep -qi "uninstall"; then
    score=$((score - 100))
  fi
  if echo "$base" | grep -qi "sdk"; then
    score=$((score + 50))
  fi
  if echo "$base" | grep -qi "blackmagic"; then
    score=$((score + 25))
  fi
  if echo "$base" | grep -qi "raw"; then
    score=$((score + 25))
  fi
  if [[ $score -gt $BEST_SCORE ]]; then
    BEST_SCORE=$score
    PKG_PATH="$f"
  fi
done < <(find "${MOUNTPOINT}" -maxdepth 3 -type f -name "*.pkg" -print0)

if [[ -z "${PKG_PATH}" ]]; then
  echo "error: could not find a .pkg inside the DMG" >&2
  exit 1
fi

echo "Expanding installer package..." >&2
pkgutil --expand "${PKG_PATH}" "${EXPANDED}" >/dev/null

SDK_PAYLOAD="${EXPANDED}/BlackmagicRawSDK.pkg/Payload"
if [[ ! -f "${SDK_PAYLOAD}" ]]; then
  echo "error: expected SDK payload not found at: ${SDK_PAYLOAD}" >&2
  exit 1
fi

echo "Extracting SDK payload..." >&2
(
  cd "${EXTRACTED}"
  cpio -idm --quiet < "${SDK_PAYLOAD}"
)

SRC_BASE="${EXTRACTED}/Applications/Blackmagic RAW/Blackmagic RAW SDK/Mac"
SRC_INCLUDE="${SRC_BASE}/Include"
SRC_LIBS="${SRC_BASE}/Libraries"

if [[ ! -f "${SRC_INCLUDE}/BlackmagicRawAPI.h" ]]; then
  echo "error: missing header: ${SRC_INCLUDE}/BlackmagicRawAPI.h" >&2
  exit 1
fi
if [[ ! -d "${SRC_LIBS}/BlackmagicRawAPI.framework" ]]; then
  echo "error: missing framework: ${SRC_LIBS}/BlackmagicRawAPI.framework" >&2
  exit 1
fi

echo "Installing headers..." >&2
ditto "${SRC_INCLUDE}/BlackmagicRawAPI.h" "${SDK_INCLUDE_DST}/BlackmagicRawAPI.h"
ditto "${SRC_INCLUDE}/BlackmagicRawAPIDispatch.cpp" "${SDK_INCLUDE_DST}/BlackmagicRawAPIDispatch.cpp"

echo "Installing framework..." >&2
rm -rf "${SDK_LIBS_DST}/BlackmagicRawAPI.framework"
ditto "${SRC_LIBS}/BlackmagicRawAPI.framework" "${SDK_LIBS_DST}/BlackmagicRawAPI.framework"

if [[ -n "${FULL_SDK_DST}" ]]; then
  FULL_SDK_DST_ABS="${FULL_SDK_DST}"
  if [[ ! "${FULL_SDK_DST_ABS}" = /* ]]; then
    FULL_SDK_DST_ABS="${REPO_ROOT}/${FULL_SDK_DST_ABS}"
  fi

  echo "Installing full SDK copy..." >&2
  rm -rf "${FULL_SDK_DST_ABS}"
  mkdir -p "$(dirname "${FULL_SDK_DST_ABS}")"
  ditto "${SRC_BASE}" "${FULL_SDK_DST_ABS}"
  echo "Full SDK installed to:" >&2
  echo "  ${FULL_SDK_DST_ABS}" >&2
fi

echo "Done." >&2
echo "SDK installed to:" >&2
echo "  ${REPO_ROOT}/sdk/blackmagic_raw_5_1/macos" >&2
