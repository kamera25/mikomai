#!/bin/sh
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
APP="$ROOT/mikomai-desktop-mac"
SDK_OVERRIDE="${MIKOMAI_MACOS_SDK:-}"
SDK_FALLBACK="/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk"
if [ -n "$SDK_OVERRIDE" ]; then
    SDK="$SDK_OVERRIDE"
elif [ -d "$SDK_FALLBACK" ]; then
    # Use the same SDK version as the validated build-app path when available.
    SDK="$SDK_FALLBACK"
else
    SDK="$(xcrun --sdk macosx --show-sdk-path 2>/dev/null || true)"
fi
if [ ! -d "$SDK" ]; then
    echo "macOS SDK not found: $SDK" >&2
    exit 1
fi
SCRATCH="${MIKOMAI_SWIFT_SCRATCH_PATH:-/private/tmp/mikomai-swift-app-build}"
CLANG_CACHE="${MIKOMAI_CLANG_MODULE_CACHE:-/private/tmp/mikomai-clang-cache}"
SWIFTPM_CACHE="${MIKOMAI_SWIFTPM_MODULE_CACHE:-/private/tmp/mikomai-swiftpm-cache}"
mkdir -p "$SCRATCH" "$CLANG_CACHE" "$SWIFTPM_CACHE"

BUILD_PROFILE="${MIKOMAI_BUILD_PROFILE:-release}"
if [ "$BUILD_PROFILE" = "debug" ]; then
    CARGO_PROFILE_FLAG=""
    SWIFT_CONFIG="debug"
    TARGET_SUBDIR="debug"
else
    CARGO_PROFILE_FLAG="--release"
    SWIFT_CONFIG="release"
    TARGET_SUBDIR="release"
fi

swift_environment() {
    MIKOMAI_RUST_PROFILE="$TARGET_SUBDIR" \
    SDKROOT="$SDK" \
    CLANG_MODULE_CACHE_PATH="$CLANG_CACHE" \
    SWIFTPM_MODULECACHE_OVERRIDE="$SWIFTPM_CACHE" \
    swift "$@"
}

MIKOMAI_WORKER_DIST_DIR="$ROOT/target/$TARGET_SUBDIR" sh "$ROOT/scripts/build-device-worker.sh"
# shellcheck disable=SC2086
cargo build $CARGO_PROFILE_FLAG -p mikomai-bindings
swift_environment build -c "$SWIFT_CONFIG" --disable-sandbox --package-path "$APP" --scratch-path "$SCRATCH"
MIKOMAI_DOCS_DIR="$ROOT/nw-docs" \
MIKOMAI_DEVICE_WORKER="$ROOT/target/$TARGET_SUBDIR/mikomai-device-worker-macos-arm64" \
MIKOMAI_ASSETS_DIR="$ROOT/mikomai-core/assets" \
DYLD_LIBRARY_PATH="$ROOT/target/$TARGET_SUBDIR${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}" \
swift_environment run -c "$SWIFT_CONFIG" --disable-sandbox --package-path "$APP" --scratch-path "$SCRATCH" Mikomai
