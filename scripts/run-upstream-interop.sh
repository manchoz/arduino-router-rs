#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="${MANIFEST:-$ROOT_DIR/.github/upstream-versions.json}"
WORK_DIR="${WORK_DIR:-$ROOT_DIR/target/upstream-interop}"
SRC_DIR="$WORK_DIR/src"
BIN_DIR="$WORK_DIR/bin"

read_manifest_field() {
  python3 - "$MANIFEST" "$1" <<'PY'
import json, sys
data = json.load(open(sys.argv[1], encoding="utf-8"))
cur = data
for part in sys.argv[2].split("."):
    cur = cur[part]
print(cur)
PY
}

ARDUINO_ROUTER_REF="${ARDUINO_ROUTER_REF:-$(read_manifest_field arduino_router.tag)}"
ARDUINO_RPCLITE_REF="${ARDUINO_RPCLITE_REF:-$(read_manifest_field arduino_rpclite.tag)}"
MSGPACK_REF="${MSGPACK_REF:-$(read_manifest_field sketch_libraries.MsgPack.tag)}"
DEBUGLOG_REF="${DEBUGLOG_REF:-$(read_manifest_field sketch_libraries.DebugLog.tag)}"
ARX_TYPE_TRAITS_REF="${ARX_TYPE_TRAITS_REF:-$(read_manifest_field sketch_libraries.ArxTypeTraits.tag)}"
ARX_CONTAINER_REF="${ARX_CONTAINER_REF:-$(read_manifest_field sketch_libraries.ArxContainer.tag)}"

clone_or_update() {
  local repo="$1"
  local ref="$2"
  local dest="$3"

  if [[ -f "$dest/.git/HEAD" && -f "$dest/.git/config" ]] &&
     git --git-dir="$dest/.git" --work-tree="$dest" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    git --git-dir="$dest/.git" --work-tree="$dest" fetch --depth 1 origin "$ref" >/dev/null 2>&1 ||
      git --git-dir="$dest/.git" --work-tree="$dest" fetch --tags --depth 1 origin >/dev/null 2>&1
    git --git-dir="$dest/.git" --work-tree="$dest" checkout -q --force FETCH_HEAD 2>/dev/null ||
      git --git-dir="$dest/.git" --work-tree="$dest" checkout -q --force "$ref"
  else
    rm -rf "$dest"
    mkdir -p "$(dirname "$dest")"
    git clone --depth 1 --branch "$ref" "https://github.com/$repo.git" "$dest"
  fi
}

mkdir -p "$SRC_DIR" "$BIN_DIR"

if [[ -z "${ARDUINO_ROUTER_BIN:-}" ]]; then
  ROUTER_SRC="$SRC_DIR/arduino-router"
  ROUTER_BIN="$BIN_DIR/arduino-router-${ARDUINO_ROUTER_REF//\//_}"
  if [[ ! -x "$ROUTER_BIN" || "$ARDUINO_ROUTER_REF" == "main" ]]; then
    clone_or_update "arduino/arduino-router" "$ARDUINO_ROUTER_REF" "$ROUTER_SRC"
    (
      cd "$ROUTER_SRC"
      go build -ldflags "-X main.Version=$ARDUINO_ROUTER_REF" -o "$ROUTER_BIN" .
    )
  fi
  export ARDUINO_ROUTER_BIN="$ROUTER_BIN"
fi

if [[ -z "${RPCLITE_PEER_BIN:-}" ]]; then
  PEER_BIN="$BIN_DIR/rpclite_peer-${ARDUINO_RPCLITE_REF//\//_}"
  if [[ ! -x "$PEER_BIN" || "$ARDUINO_RPCLITE_REF" == "main" ]]; then
    clone_or_update "arduino-libraries/Arduino_RPClite" "$ARDUINO_RPCLITE_REF" "$SRC_DIR/Arduino_RPClite"
    clone_or_update "hideakitai/MsgPack" "$MSGPACK_REF" "$SRC_DIR/MsgPack"
    clone_or_update "hideakitai/DebugLog" "$DEBUGLOG_REF" "$SRC_DIR/DebugLog"
    clone_or_update "hideakitai/ArxTypeTraits" "$ARX_TYPE_TRAITS_REF" "$SRC_DIR/ArxTypeTraits"
    clone_or_update "hideakitai/ArxContainer" "$ARX_CONTAINER_REF" "$SRC_DIR/ArxContainer"

    RPCLITE_DIR="$SRC_DIR/Arduino_RPClite" \
    MSGPACK_DIR="$SRC_DIR/MsgPack" \
    DEBUGLOG_DIR="$SRC_DIR/DebugLog" \
    ARX_TYPE_TRAITS_DIR="$SRC_DIR/ArxTypeTraits" \
    ARX_CONTAINER_DIR="$SRC_DIR/ArxContainer" \
    OUT_BIN="$PEER_BIN" \
      "$ROOT_DIR/scripts/build-rpclite-peer.sh"
  fi
  export RPCLITE_PEER_BIN="$PEER_BIN"
fi

export EXPECTED_ROUTER_VERSION="${EXPECTED_ROUTER_VERSION:-$ARDUINO_ROUTER_REF}"

cargo test --all-features --test upstream_interop -- --ignored --test-threads=1 --nocapture
