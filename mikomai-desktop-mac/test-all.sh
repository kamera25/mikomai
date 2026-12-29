#!/bin/sh
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
APP="$ROOT/mikomai-desktop-mac"

resolve_sdk() {
    if [ -n "${MIKOMAI_MACOS_SDK:-}" ]; then
        printf '%s\n' "$MIKOMAI_MACOS_SDK"
        return 0
    fi
    if [ -n "${SDKROOT:-}" ]; then
        printf '%s\n' "$SDKROOT"
        return 0
    fi
    if command -v xcrun >/dev/null 2>&1; then
        detected="$(xcrun --sdk macosx --show-sdk-path 2>/dev/null || true)"
        if [ -n "$detected" ] && [ -d "$detected" ]; then
            printf '%s\n' "$detected"
            return 0
        fi
    fi
    printf '%s\n' "/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk"
}

SDK="$(resolve_sdk)"
SCRATCH="${MIKOMAI_SWIFT_SCRATCH_PATH:-$ROOT/target/swift-build}"
CLANG_CACHE="${MIKOMAI_CLANG_MODULE_CACHE:-$ROOT/target/clang-module-cache}"
SWIFTPM_CACHE="${MIKOMAI_SWIFTPM_MODULE_CACHE:-$ROOT/target/swiftpm-module-cache}"
MODULE_MAP="$APP/Sources/MikomaiGeneratedFFI/include/module.modulemap"

WORK_ROOT="$(mktemp -d "${TMPDIR:-/private/tmp}/mikomai-check.XXXXXX")"
cleanup() {
    if [ "${MIKOMAI_KEEP_CHECK_ARTIFACTS:-0}" != "1" ]; then
        rm -rf "$WORK_ROOT"
    else
        printf 'Kept check artifacts: %s\n' "$WORK_ROOT"
    fi
}
trap cleanup EXIT HUP INT TERM

mkdir -p "$CLANG_CACHE" "$SWIFTPM_CACHE"

resolve_products_dir() {
    for candidate in \
        "$SCRATCH/out/Products/Debug" \
        "$SCRATCH/debug" \
        "$APP/.build/debug"
    do
        if [ -f "$candidate/MikomaiDesktopCore.o" ] && [ -f "$candidate/MikomaiBindings.o" ]; then
            printf '%s\n' "$candidate"
            return 0
        fi
    done
    printf 'error: MikomaiDesktopCore.o / MikomaiBindings.o not found under %s or %s/.build/debug. Run test-all.sh core first.\n' "$SCRATCH" "$APP" >&2
    return 1
}

resolve_lib_dir() {
    if [ -e "$ROOT/target/debug/libmikomai_bindings.dylib" ] || [ -e "$ROOT/target/debug/libmikomai_bindings.a" ]; then
        printf '%s\n' "$ROOT/target/debug"
        return 0
    fi
    printf '%s\n' "$ROOT/target/debug/deps"
}

resolve_resource_accessor() {
    canonical="$SCRATCH/out/Intermediates.noindex/Mikomai.build/Debug/Mikomai-p.build/DerivedSources/resource_bundle_accessor.swift"
    if [ -f "$canonical" ]; then
        printf '%s\n' "$canonical"
        return 0
    fi
    find "$SCRATCH" -name resource_bundle_accessor.swift -print -quit 2>/dev/null || true
}

run_core() {
    sh "$APP/test-core.sh" "$@"
}

run_debug_terminal() {
    check_dir="$WORK_ROOT/debug-terminal"
    mkdir -p "$check_dir"
    swiftc -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        "$APP/Sources/MikomaiDesktopMac/CoreDebugTerminal.swift" \
        "$APP/Tests/DebugTerminalChecks/DebugTerminalChecks.swift" \
        -o "$check_dir/check"
    "$check_dir/check"
}

run_pane_drag() {
    check_dir="$WORK_ROOT/pane-drag"
    mkdir -p "$check_dir"
    sed '/^import MikomaiDesktopCore$/d' "$APP/Sources/MikomaiDesktopMac/PaneDragCollapse.swift" > "$check_dir/PaneDragCollapse.swift"
    swiftc -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        "$APP/Sources/MikomaiDesktopCore/PaneResizePolicy.swift" \
        "$check_dir/PaneDragCollapse.swift" \
        "$APP/Tests/PaneDragCollapseChecks/PaneDragCollapseChecks.swift" \
        -o "$check_dir/check"
    "$check_dir/check"
}

run_chat_composer() {
    check_dir="$WORK_ROOT/chat-composer"
    mkdir -p "$check_dir"
    swiftc -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        -emit-library -emit-module -module-name MikomaiDesktopCore \
        "$APP"/Sources/MikomaiDesktopCore/*.swift \
        -emit-module-path "$check_dir/MikomaiDesktopCore.swiftmodule" \
        -o "$check_dir/libMikomaiDesktopCore.dylib"
    swiftc -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        -I "$check_dir" -L "$check_dir" -lMikomaiDesktopCore \
        -Xlinker -rpath -Xlinker "$check_dir" \
        "$APP/Sources/MikomaiDesktopMac/ChatComposer.swift" \
        "$APP/Sources/MikomaiDesktopMac/KeyboardNavigation.swift" \
        "$APP/Sources/MikomaiDesktopMac/ReadableContent.swift" \
        "$APP/Sources/MikomaiDesktopMac/AccessibleTextField.swift" \
        "$APP/Sources/MikomaiDesktopMac/AccessibleButton.swift" \
        "$APP/Sources/MikomaiDesktopMac/AccessibleControls.swift" \
        "$APP/Tests/ChatComposerChecks/ChatComposerChecks.swift" \
        -o "$check_dir/checks"
    "$check_dir/checks"
}

run_local_routing() {
    check_dir="$WORK_ROOT/local-routing"
    mkdir -p "$check_dir"
    sh "$APP/test-core.sh" --skip-build --filter HostNetworkQueryTests.readsMeasuredRouteTableThroughTypedPort
    products_dir="$(resolve_products_dir)"
    lib_dir="$(resolve_lib_dir)"
    swiftc -parse-as-library -swift-version 6 -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        -I "$products_dir" \
        -Xcc "-fmodule-map-file=$MODULE_MAP" \
        "$products_dir/MikomaiDesktopCore.o" \
        "$products_dir/MikomaiBindings.o" \
        "$APP/Tests/LocalRoutingChecks/LocalRoutingChecks.swift" \
        -L "$lib_dir" -lmikomai_bindings \
        -Xlinker -rpath -Xlinker "$lib_dir" \
        -o "$check_dir/check"
    "$check_dir/check"
}

APP_SHARED_READY=0

ensure_app_shared() {
    if [ "$APP_SHARED_READY" -eq 1 ]; then
        return 0
    fi
    shared_dir="$WORK_ROOT/app-shared"
    mkdir -p "$shared_dir"
    products_dir="$(resolve_products_dir)"
    lib_dir="$(resolve_lib_dir)"
    accessor="$(resolve_resource_accessor)"

    sed '/^@main$/d' "$APP/Sources/MikomaiDesktopMac/MikomaiDesktopMac.swift" > "$shared_dir/MikomaiDesktopMac.swift"
    set -- "$shared_dir/MikomaiDesktopMac.swift"
    for source in "$APP"/Sources/MikomaiDesktopMac/*.swift; do
        case "$source" in
            */MikomaiDesktopMac.swift) ;;
            *) set -- "$@" "$source" ;;
        esac
    done
    if [ -n "$accessor" ] && [ -f "$accessor" ]; then
        set -- "$@" "$accessor"
    fi

    swiftc -suppress-warnings -enable-testing -parse-as-library -whole-module-optimization \
        -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        -I "$products_dir" \
        -Xcc "-fmodule-map-file=$MODULE_MAP" \
        -emit-object -emit-module -module-name MikomaiAppShared \
        -emit-module-path "$shared_dir/MikomaiAppShared.swiftmodule" \
        -o "$shared_dir/MikomaiAppShared.o" \
        "$@"
    APP_SHARED_READY=1
}

run_app_harness() {
    suite_name="$1"
    check_source="$2"
    check_dir="$WORK_ROOT/$suite_name"
    mkdir -p "$check_dir"
    printf '%s' '{"modelPath":null}' > "$check_dir/settings.json"

    products_dir="$(resolve_products_dir)"
    lib_dir="$(resolve_lib_dir)"
    shared_dir="$WORK_ROOT/app-shared"
    ensure_app_shared

    export MIKOMAI_CHECK_DIR="$check_dir"
    export MIKOMAI_EXECUTION_CHECK_DIR="$check_dir"
    export MIKOMAI_DIAGRAM_CHECK_DIR="$check_dir"

    {
        printf 'import Foundation\n'
        printf 'import AppKit\n'
        printf 'import SwiftUI\n'
        printf '@testable import MikomaiAppShared\n'
        cat "$check_source"
    } > "$check_dir/check.swift"

    swiftc -suppress-warnings -sdk "$SDK" -module-cache-path "$CLANG_CACHE" \
        -I "$products_dir" -I "$shared_dir" \
        -Xcc "-fmodule-map-file=$MODULE_MAP" \
        -L "$lib_dir" -lmikomai_bindings \
        -Xlinker -rpath -Xlinker "$lib_dir" \
        "$products_dir/MikomaiDesktopCore.o" \
        "$products_dir/MikomaiBindings.o" \
        "$shared_dir/MikomaiAppShared.o" \
        "$check_dir/check.swift" \
        -o "$check_dir/check"

    if [ -d "$products_dir/Mikomai_Mikomai.bundle" ]; then
        cp -R "$products_dir/Mikomai_Mikomai.bundle" "$check_dir/"
    fi

    "$check_dir/check"

    if [ "$suite_name" = "execution-queue" ] && [ -f "$check_dir/execution-queue.png" ]; then
        printf 'Preview: %s/execution-queue.png\n' "$check_dir"
    fi
}

run_suite() {
    suite="$1"
    shift || true
    printf '=== Running macOS check suite: %s ===\n' "$suite"
    case "$suite" in
        core) run_core "$@" ;;
        debug-terminal) run_debug_terminal ;;
        pane-drag) run_pane_drag ;;
        chat-composer) run_chat_composer ;;
        local-routing) run_local_routing ;;
        chat-window) run_app_harness "chat-window" "${MIKOMAI_WINDOW_CHECK_SOURCE:-$APP/Tests/ChatWindowChecks/ChatWindowChecks.swift}" ;;
        chat-scroll) run_app_harness "chat-scroll" "$APP/Tests/ChatScrollChecks/ChatScrollChecks.swift" ;;
        connections) run_app_harness "connections" "${MIKOMAI_WINDOW_CHECK_SOURCE:-$APP/Tests/ConnectionInteractionChecks/ConnectionInteractionChecks.swift}" ;;
        accessibility) run_app_harness "accessibility" "${MIKOMAI_WINDOW_CHECK_SOURCE:-$APP/Tests/AccessibilityChecks/AccessibilityChecks.swift}" ;;
        execution-queue) run_app_harness "execution-queue" "${MIKOMAI_EXECUTION_CHECK_SOURCE:-$APP/Tests/ExecutionQueueChecks/ExecutionQueueChecks.swift}" ;;
        agent-task-rerun) run_app_harness "agent-task-rerun" "$APP/Tests/AgentTaskRerunChecks/AgentTaskRerunChecks.swift" ;;
        network-diagram) run_app_harness "network-diagram" "$APP/Tests/NetworkDiagramChecks/NetworkDiagramChecks.swift" ;;
        interface) run_app_harness "interface" "$APP/Tests/InterfaceChecks/InterfaceChecks.swift" ;;
        headless)
            run_suite core "$@"
            run_suite debug-terminal
            run_suite local-routing
            ;;
        all)
            run_suite core "$@"
            run_suite debug-terminal
            run_suite pane-drag
            run_suite chat-composer
            run_suite local-routing
            run_suite chat-window
            run_suite chat-scroll
            run_suite connections
            run_suite accessibility
            run_suite execution-queue
            run_suite agent-task-rerun
            run_suite network-diagram
            ;;
        *)
            printf 'Unknown suite: %s\n' "$suite" >&2
            printf 'Usage: %s [all|headless|core|debug-terminal|pane-drag|chat-composer|local-routing|chat-window|chat-scroll|connections|accessibility|execution-queue|agent-task-rerun|network-diagram|interface] [args...]\n' "$0" >&2
            exit 2
            ;;
    esac
}

TARGET="${1:-all}"
if [ "$#" -gt 0 ]; then
    shift
fi
run_suite "$TARGET" "$@"
