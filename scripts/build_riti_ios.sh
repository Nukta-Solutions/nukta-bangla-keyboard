#!/bin/bash
# Builds riti for iPhone, iPad and the simulator as riti-bridge/lib/NuktaRiti.xcframework.
# Package.swift picks it up when it exists.
set -euo pipefail
cd "$(dirname "$0")/../riti-bridge"

command -v cargo >/dev/null || [ ! -f "$HOME/.cargo/env" ] || source "$HOME/.cargo/env"
command -v cargo >/dev/null || { echo "Rust is missing: install it from https://rustup.rs" >&2; exit 1; }

export IPHONEOS_DEPLOYMENT_TARGET=16.0
TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
rustup target add "${TARGETS[@]}" >/dev/null 2>&1 || true
for target in "${TARGETS[@]}"; do
    cargo build --release --locked --lib --target "$target" 2>&1 | grep -vE '^\s*(Compiling|Fresh|Finished|Updating|Locking|Downloaded|Downloading)' || true
    [ -f "target/$target/release/libnukta_riti.a" ] || { echo "riti build failed for $target" >&2; exit 1; }
done

mkdir -p lib/ios-simulator
lipo -create target/{aarch64-apple-ios-sim,x86_64-apple-ios}/release/libnukta_riti.a -output lib/ios-simulator/libnukta_riti.a
rm -rf lib/NuktaRiti.xcframework
xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libnukta_riti.a \
    -library lib/ios-simulator/libnukta_riti.a \
    -output lib/NuktaRiti.xcframework >/dev/null
echo "Built riti-bridge/lib/NuktaRiti.xcframework"
