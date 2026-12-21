#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/gnu}"
build_plugin() {
  cargo build --locked --release
  cp "$CARGO_TARGET_DIR/release/pumpdump.dll" build/PumpDump.asi
}
case "${1:-release}" in
  release|all) build_plugin;;
  test)
    cargo test --locked --release --lib
    build_plugin
    mkdir -p build/qa
    rustc --edition 2021 --crate-type cdylib qa/mock_core.rs -o build/qa/vise_core.dll
    rustc --edition 2021 qa/host.rs -o build/qa/host.exe
    (cd build/qa && ./host.exe ../PumpDump.asi)
    ;;
  live) cargo test --locked --release --lib live_ -- --ignored --nocapture --test-threads=1;;
  *) echo "Use release, test or live"; exit 2;;
esac
