#!/bin/sh
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
APP="$ROOT/mikomai-desktop-mac"
DIST="$APP/dist"
BUNDLE="$DIST/Mikomai.app"
SDK_OVERRIDE="${MIKOMAI_MACOS_SDK:-}"
SDK_FALLBACK="/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk"
if [ -n "$SDK_OVERRIDE" ]; then
    SDK="$SDK_OVERRIDE"
elif [ -d "$SDK_FALLBACK" ]; then
    # Prefer the toolchain version used by the validated Swift build when it is installed.
    SDK="$SDK_FALLBACK"
else
    SDK="$(xcrun --sdk macosx --show-sdk-path 2>/dev/null || true)"
    if [ ! -d "$SDK" ]; then
        echo "macOS SDK not found: $SDK" >&2
        exit 1
    fi
fi
SCRATCH="${MIKOMAI_SWIFT_SCRATCH_PATH:-$ROOT/target/swift-build}"
CLANG_CACHE="${MIKOMAI_CLANG_MODULE_CACHE:-$ROOT/target/clang-module-cache}"
SWIFTPM_CACHE="${MIKOMAI_SWIFTPM_MODULE_CACHE:-$ROOT/target/swiftpm-module-cache}"

if [ ! -d "$SDK" ]; then
    echo "macOS SDK not found: $SDK" >&2
    exit 1
fi

if [ -z "${RUSTC_WRAPPER:-}" ] && command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER="sccache"
    export CMAKE_C_COMPILER_LAUNCHER="${CMAKE_C_COMPILER_LAUNCHER:-sccache}"
    export CMAKE_CXX_COMPILER_LAUNCHER="${CMAKE_CXX_COMPILER_LAUNCHER:-sccache}"
fi

mkdir -p "$DIST" "$SCRATCH" "$CLANG_CACHE" "$SWIFTPM_CACHE"
BUILD_PROFILE="${MIKOMAI_BUILD_PROFILE:-release}"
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

copy_fast() {
    if cp -c "$@" 2>/dev/null; then
        return 0
    fi
    cp "$@"
}

WORKER_LOG="$(mktemp "${TMPDIR:-/tmp}/mikomai-worker.XXXXXX")"
MIKOMAI_WORKER_DIST_DIR="$ROOT/target/$TARGET_SUBDIR" sh "$ROOT/scripts/build-device-worker.sh" >"$WORKER_LOG" 2>&1 &
WORKER_PID=$!
CARGO_STATUS=0
# shellcheck disable=SC2086
cargo build $CARGO_PROFILE_FLAG -p mikomai-rag-ingest --bin mikomai-rag-ingest -p mikomai-bindings --manifest-path "$ROOT/Cargo.toml" || CARGO_STATUS=$?
WORKER_STATUS=0
wait "$WORKER_PID" || WORKER_STATUS=$?
cat "$WORKER_LOG"
rm -f "$WORKER_LOG"
if [ "$CARGO_STATUS" -ne 0 ] || [ "$WORKER_STATUS" -ne 0 ]; then
    exit 1
fi
build_swift() {
    # SwiftPM's Xcode backend can record the deployment target as the SDK
    # version. AppKit uses the linked SDK to enable the modern window controls.
    SDK_VERSION="$(xcrun --sdk "$SDK" --show-sdk-version)"
    DEPLOYMENT_VERSION="$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$APP/Info.plist")"
    MIKOMAI_RUST_PROFILE="$TARGET_SUBDIR" \
    SDKROOT="$SDK" \
    CLANG_MODULE_CACHE_PATH="$CLANG_CACHE" \
    SWIFTPM_MODULECACHE_OVERRIDE="$SWIFTPM_CACHE" \
    swift build -c "$SWIFT_CONFIG" --disable-sandbox --disable-experimental-prebuilts --sdk "$SDK" --package-path "$APP" --scratch-path "$SCRATCH" \
        -Xlinker -platform_version -Xlinker macos \
        -Xlinker "$DEPLOYMENT_VERSION" -Xlinker "$SDK_VERSION"
}
if ! build_swift; then
    if [ -n "$SDK_OVERRIDE" ] || [ "$SDK" = "$SDK_FALLBACK" ] || [ ! -d "$SDK_FALLBACK" ]; then
        echo "Swift build failed with SDK: $SDK" >&2
        exit 1
    fi
    echo "Active SDK build failed; retrying with $SDK_FALLBACK" >&2
    SDK="$SDK_FALLBACK"
    build_swift
fi
PRODUCTS="$(MIKOMAI_RUST_PROFILE="$TARGET_SUBDIR" SDKROOT="$SDK" CLANG_MODULE_CACHE_PATH="$CLANG_CACHE" SWIFTPM_MODULECACHE_OVERRIDE="$SWIFTPM_CACHE" swift build -c "$SWIFT_CONFIG" --disable-sandbox --disable-experimental-prebuilts --sdk "$SDK" --package-path "$APP" --scratch-path "$SCRATCH" --show-bin-path)"

STAGING="$(mktemp -d "$DIST/.Mikomai.XXXXXX")"
STAGED_APP="$STAGING/Mikomai.app"
CONTENTS="$STAGED_APP/Contents"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Frameworks" "$CONTENTS/Resources"
copy_fast "$APP/Info.plist" "$CONTENTS/Info.plist"
copy_fast "$APP/Sources/MikomaiDesktopMac/Resources/AppIcon.icns" "$CONTENTS/Resources/AppIcon.icns"
copy_fast -R "$PRODUCTS/Mikomai_Mikomai.bundle" "$CONTENTS/Resources/"
copy_fast "$PRODUCTS/Mikomai" "$CONTENTS/MacOS/Mikomai"
BINDINGS_DYLIB="$ROOT/target/$TARGET_SUBDIR/libmikomai_bindings.dylib"
if [ ! -f "$BINDINGS_DYLIB" ]; then
    BINDINGS_DYLIB="$ROOT/target/$TARGET_SUBDIR/deps/libmikomai_bindings.dylib"
fi
copy_fast "$BINDINGS_DYLIB" "$CONTENTS/Frameworks/libmikomai_bindings.dylib"
copy_fast -R "$ROOT/nw-docs" "$CONTENTS/Resources/nw-docs"
copy_fast "$ROOT/target/$TARGET_SUBDIR/mikomai-rag-ingest" "$CONTENTS/Resources/mikomai-rag-ingest"
chmod 755 "$CONTENTS/Resources/mikomai-rag-ingest"
copy_fast "$ROOT/target/$TARGET_SUBDIR/mikomai-device-worker-macos-arm64" "$CONTENTS/Resources/mikomai-device-worker-macos-arm64"
chmod 755 "$CONTENTS/Resources/mikomai-device-worker-macos-arm64"
touch "$CONTENTS/Resources/.mikomai-development-bundle"
install_name_tool -id @rpath/libmikomai_bindings.dylib "$CONTENTS/Frameworks/libmikomai_bindings.dylib"
LINKED_BINDINGS="$(otool -L "$CONTENTS/MacOS/Mikomai" | awk '/libmikomai_bindings\.dylib/ { print $1; exit }')"
if [ -n "$LINKED_BINDINGS" ] && [ "$LINKED_BINDINGS" != "@rpath/libmikomai_bindings.dylib" ]; then
    install_name_tool -change "$LINKED_BINDINGS" @rpath/libmikomai_bindings.dylib "$CONTENTS/MacOS/Mikomai"
fi
# macOS 27 hides the ARP cache from apps without the Network Topology
# Observation capability. It requires an authorised signing identity; adding
# the restricted entitlement to an ad-hoc signature prevents the app launching.
SIGN_IDENTITY="${MIKOMAI_CODESIGN_IDENTITY:--}"
if [ "$SIGN_IDENTITY" = "-" ]; then
    codesign --force --deep --sign - "$STAGED_APP"
    if [ "${MIKOMAI_VERIFY_CODESIGN:-0}" = "1" ]; then
        codesign --verify --deep --strict "$STAGED_APP"
    fi
else
    if [ -n "${MIKOMAI_PROVISIONING_PROFILE:-}" ]; then
        cp "$MIKOMAI_PROVISIONING_PROFILE" "$CONTENTS/embedded.provisionprofile"
    fi
    codesign --force --sign "$SIGN_IDENTITY" "$CONTENTS/Frameworks/libmikomai_bindings.dylib"
    codesign --force --sign "$SIGN_IDENTITY" --entitlements "$APP/NetworkTopology.entitlements" "$STAGED_APP"
    codesign --verify --deep --strict "$STAGED_APP"
fi
if [ -e "$BUNDLE" ]; then
    if [ ! -f "$BUNDLE/Contents/Resources/.mikomai-development-bundle" ]; then
        echo "Refusing to replace an app bundle not created by this script: $BUNDLE" >&2
        exit 1
    fi
    mv "$BUNDLE" "$STAGING/Previous.app"
fi
mv "$STAGED_APP" "$BUNDLE"
if [ -d "$STAGING/Previous.app" ]; then rm -rf "$STAGING/Previous.app"; fi
rmdir "$STAGING"
printf 'Built app: %s\n' "$BUNDLE"
