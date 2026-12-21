#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/gnu}"
build_plugin() {
  local name=PumpDump
  local flags=()
  if [[ $1 == dev ]]; then name=PumpDump.dev; flags+=(--features dev); fi
  cargo build --locked --release "${flags[@]}"
  cp "$CARGO_TARGET_DIR/release/pumpdump.dll" "build/$name.dll"
  cp "build/$name.dll" "build/$name.asi"
}
case "${1:-all}" in
  release|dev) build_plugin "$1";;
  all) build_plugin release; build_plugin dev;;
  test)
    cargo test --locked --release --lib
    cargo test --locked --release --lib --features dev
    build_plugin release
    build_plugin dev
    mkdir -p build/qa
    rustc --edition 2021 --crate-type cdylib qa/mock_core.rs -o build/qa/vise_core.dll
    rustc --edition 2021 qa/host.rs -o build/qa/host.exe
    if grep -aFq 'paint.summary' build/PumpDump.dll; then exit 1; fi
    grep -aFq 'paint.summary' build/PumpDump.dev.dll
    (cd build/qa && ./host.exe ../PumpDump.asi && ./host.exe ../PumpDump.dev.asi)
    ;;
  live) cargo test --locked --release --lib live_ -- --ignored --nocapture;;
  *) echo "Use all, release, dev, test or live"; exit 2;;
esac
