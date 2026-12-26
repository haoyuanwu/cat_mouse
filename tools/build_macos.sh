#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
python3 tools/build_web.py
cargo build --release --locked --target aarch64-apple-darwin --bin mewstep
cargo build --release --locked --target x86_64-apple-darwin --bin mewstep
python3 tools/package_mac.py "$@"
