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
SCRATCH="${MIKOMAI_SWIFT_SCRATCH_PATH:-$ROOT/target/swift-build}"
CLANG_CACHE="${MIKOMAI_CLANG_MODULE_CACHE:-$ROOT/target/clang-module-cache}"
SWIFTPM_CACHE="${MIKOMAI_SWIFTPM_MODULE_CACHE:-$ROOT/target/swiftpm-module-cache}"
mkdir -p "$SCRATCH" "$CLANG_CACHE" "$SWIFTPM_CACHE"

if [ -z "${RUSTC_WRAPPER:-}" ] && command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER="sccache"
    export CMAKE_C_COMPILER_LAUNCHER="${CMAKE_C_COMPILER_LAUNCHER:-sccache}"
    export CMAKE_CXX_COMPILER_LAUNCHER="${CMAKE_CXX_COMPILER_LAUNCHER:-sccache}"
fi

BUILD_PROFILE="${MIKOMAI_BUILD_PROFILE:-dev-release}"
case "$BUILD_PROFILE" in
    debug)
        CARGO_PROFILE_FLAG=""
        SWIFT_CONFIG="debug"
        TARGET_SUBDIR="debug"
        ;;
    release)
        CARGO_PROFILE_FLAG="--release"
        SWIFT_CONFIG="release"
        TARGET_SUBDIR="release"
        ;;
    *)
        CARGO_PROFILE_FLAG="--profile $BUILD_PROFILE"
        SWIFT_CONFIG="release"
        TARGET_SUBDIR="$BUILD_PROFILE"
        ;;
esac

swift_environment() {
    MIKOMAI_RUST_PROFILE="$TARGET_SUBDIR" \
    SDKROOT="$SDK" \
    CLANG_MODULE_CACHE_PATH="$CLANG_CACHE" \
    SWIFTPM_MODULECACHE_OVERRIDE="$SWIFTPM_CACHE" \
    swift "$@"
}

if [ "${MIKOMAI_DEV_PYTHON_WORKER:-0}" = "1" ]; then
    WORKER_PATH="$ROOT/workers/device-worker/worker.py"
    # shellcheck disable=SC2086
    cargo build $CARGO_PROFILE_FLAG -p mikomai-bindings
else
    WORKER_LOG="$(mktemp "${TMPDIR:-/tmp}/mikomai-worker.XXXXXX")"
    MIKOMAI_WORKER_DIST_DIR="$ROOT/target/$TARGET_SUBDIR" sh "$ROOT/scripts/build-device-worker.sh" >"$WORKER_LOG" 2>&1 &
    WORKER_PID=$!
    CARGO_STATUS=0
    # shellcheck disable=SC2086
    cargo build $CARGO_PROFILE_FLAG -p mikomai-bindings || CARGO_STATUS=$?
    WORKER_STATUS=0
    wait "$WORKER_PID" || WORKER_STATUS=$?
    cat "$WORKER_LOG"
    rm -f "$WORKER_LOG"
    if [ "$CARGO_STATUS" -ne 0 ] || [ "$WORKER_STATUS" -ne 0 ]; then
        exit 1
    fi
    WORKER_PATH="$ROOT/target/$TARGET_SUBDIR/mikomai-device-worker-macos-arm64"
fi

swift_environment build -c "$SWIFT_CONFIG" --disable-sandbox --disable-experimental-prebuilts --sdk "$SDK" --package-path "$APP" --scratch-path "$SCRATCH"
PRODUCTS="$(swift_environment build -c "$SWIFT_CONFIG" --disable-sandbox --disable-experimental-prebuilts --sdk "$SDK" --package-path "$APP" --scratch-path "$SCRATCH" --show-bin-path)"
MIKOMAI_DOCS_DIR="$ROOT/nw-docs" \
MIKOMAI_DEVICE_WORKER="$WORKER_PATH" \
MIKOMAI_ASSETS_DIR="$ROOT/mikomai-core/assets" \
DYLD_LIBRARY_PATH="$ROOT/target/$TARGET_SUBDIR${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}" \
"$PRODUCTS/Mikomai"
