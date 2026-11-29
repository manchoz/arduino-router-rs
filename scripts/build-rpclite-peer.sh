#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

: "${RPCLITE_DIR:?Set RPCLITE_DIR to Arduino_RPClite checkout}"
: "${MSGPACK_DIR:?Set MSGPACK_DIR to MsgPack checkout}"
: "${DEBUGLOG_DIR:?Set DEBUGLOG_DIR to DebugLog checkout}"
: "${ARX_TYPE_TRAITS_DIR:?Set ARX_TYPE_TRAITS_DIR to ArxTypeTraits checkout}"
: "${ARX_CONTAINER_DIR:?Set ARX_CONTAINER_DIR to ArxContainer checkout}"
OUT_BIN="${OUT_BIN:-$ROOT_DIR/target/upstream-interop/bin/rpclite_peer}"

mkdir -p "$(dirname "$OUT_BIN")"

CXX="${CXX:-g++}"
EXTRA_LIBS=()
if [[ "$(uname -s)" == "Linux" ]]; then
  EXTRA_LIBS+=("-lutil")
fi

INCLUDE_FLAGS=(
  "-I$ROOT_DIR/tests/interop/rpclite_peer/shim"
  "-I$RPCLITE_DIR/src"
  "-I$MSGPACK_DIR"
  "-I$DEBUGLOG_DIR"
  "-I$ARX_TYPE_TRAITS_DIR"
  "-I$ARX_CONTAINER_DIR"
)

for d in "$MSGPACK_DIR/src" "$DEBUGLOG_DIR/src" "$ARX_TYPE_TRAITS_DIR/src" "$ARX_CONTAINER_DIR/src"; do
  if [[ -d "$d" ]]; then
    INCLUDE_FLAGS+=("-I$d")
  fi
done

"$CXX" -std=c++17 -O2 -Wall -Wextra \
  "${INCLUDE_FLAGS[@]}" \
  "$ROOT_DIR/tests/interop/rpclite_peer/main.cpp" \
  -o "$OUT_BIN" \
  "${EXTRA_LIBS[@]}"

echo "Built $OUT_BIN"
