#!/usr/bin/env bash
# Build claudiad and claudia-hook and put them where Tauri bundles them
# (src-tauri/binaries/<name>-<target triple>[.exe]).
#
#   ./desktop/prepare.sh            # debug build for this machine
#   ./desktop/prepare.sh --release  # release build (CI)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROFILE=debug
FLAGS=()
if [[ "${1:-}" == "--release" ]]; then
  PROFILE=release
  FLAGS+=(--release)
fi

TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
EXT=""
[[ "$TRIPLE" == *windows* ]] && EXT=".exe"

cargo build --manifest-path "$ROOT/Cargo.toml" -p claudiad -p claudia-hook ${FLAGS[@]+"${FLAGS[@]}"}

OUT="$ROOT/desktop/src-tauri/binaries"
mkdir -p "$OUT"
for bin in claudiad claudia-hook; do
  cp "$ROOT/target/$PROFILE/$bin$EXT" "$OUT/$bin-$TRIPLE$EXT"
done
echo "▸ helpers ready in $OUT for $TRIPLE"
