#!/bin/sh
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
APP="$ROOT/mikomai-desktop-mac"
SDK_OVERRIDE="${MIKOMAI_MACOS_SDK:-${SDKROOT:-}}"
if [ -n "$SDK_OVERRIDE" ]; then
    SDK="$SDK_OVERRIDE"
elif [ -d "/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk" ]; then
    SDK="/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk"
else
    SDK="$(xcrun --sdk macosx --show-sdk-path)"
fi
SCRATCH="${MIKOMAI_SWIFT_SCRATCH_PATH:-$ROOT/target/swift-build}"
CLANG_CACHE="${MIKOMAI_CLANG_MODULE_CACHE:-$ROOT/target/clang-module-cache}"
SWIFTPM_CACHE="${MIKOMAI_SWIFTPM_MODULE_CACHE:-$ROOT/target/swiftpm-module-cache}"
mkdir -p "$SCRATCH" "$CLANG_CACHE" "$SWIFTPM_CACHE"

if [ -z "${RUSTC_WRAPPER:-}" ] && command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER="sccache"
    export CMAKE_C_COMPILER_LAUNCHER="${CMAKE_C_COMPILER_LAUNCHER:-sccache}"
    export CMAKE_CXX_COMPILER_LAUNCHER="${CMAKE_CXX_COMPILER_LAUNCHER:-sccache}"
fi

cargo build -p mikomai-bindings --manifest-path "$ROOT/Cargo.toml"
# Match the application's SDK and caches. Compile the macro dependency from
# source so testing does not depend on downloadable prebuilt artifacts.
SDKROOT="$SDK" \
CLANG_MODULE_CACHE_PATH="$CLANG_CACHE" \
SWIFTPM_MODULECACHE_OVERRIDE="$SWIFTPM_CACHE" \
swift test --disable-sandbox --disable-experimental-prebuilts \
    --package-path "$APP" --scratch-path "$SCRATCH" "$@"
