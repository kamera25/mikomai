#!/bin/sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
if [ -n "${MIKOMAI_BUILD_PYTHON:-}" ]; then
    PYTHON="$MIKOMAI_BUILD_PYTHON"
elif [ -x "$ROOT/venv/bin/python" ]; then
    PYTHON="$ROOT/venv/bin/python"
else
    PYTHON="python3"
fi
DIST_DIR="${MIKOMAI_WORKER_DIST_DIR:-$ROOT/target/debug}"
mkdir -p "$DIST_DIR"

MACHINE="$(uname -m | tr '[:upper:]' '[:lower:]')"
case "$MACHINE" in
    arm64|aarch64) ARCH_TAG="arm64" ;;
    *) ARCH_TAG="x64" ;;
esac
case "$(uname -s)" in
    Darwin) WORKER_NAME="mikomai-device-worker-macos-$ARCH_TAG" ;;
    Linux) WORKER_NAME="mikomai-device-worker-linux-$ARCH_TAG" ;;
    *) WORKER_NAME="mikomai-device-worker-$(uname -s | tr '[:upper:]' '[:lower:]')-$ARCH_TAG" ;;
esac
WORKER_BIN="$DIST_DIR/$WORKER_NAME"
STAMP_FILE="$DIST_DIR/.${WORKER_NAME}.stamp"

CURRENT_STAMP="$("$PYTHON" - "$ROOT" <<'PY'
import hashlib, platform, sys
from pathlib import Path

root = Path(sys.argv[1])
h = hashlib.sha256()
h.update(sys.version.encode())
h.update(platform.machine().encode())
inputs = [
    root / "workers" / "device-worker" / "worker.py",
    root / "workers" / "device-worker" / "worker.spec",
    root / "workers" / "device-worker" / "requirements-build.txt",
]
network_dir = root / "mikomai-core" / "assets" / "network"
if network_dir.is_dir():
    inputs.extend(sorted(p for p in network_dir.rglob("*") if p.is_file() and "__pycache__" not in p.parts))
for path in inputs:
    if path.is_file():
        h.update(str(path.relative_to(root)).encode())
        h.update(b"\0")
        h.update(path.read_bytes())
        h.update(b"\0")
print(h.hexdigest())
PY
)"

if [ "${MIKOMAI_FORCE_WORKER_BUILD:-0}" != "1" ] && [ -x "$WORKER_BIN" ] && [ -f "$STAMP_FILE" ] && [ "$(cat "$STAMP_FILE")" = "$CURRENT_STAMP" ]; then
    printf 'device-worker up to date: %s\n' "$WORKER_BIN"
    exit 0
fi

CLEAN_FLAG=""
if [ "${MIKOMAI_WORKER_CLEAN:-0}" = "1" ]; then
    CLEAN_FLAG="--clean"
fi

# shellcheck disable=SC2086
PYINSTALLER_CONFIG_DIR="$ROOT/target/device-worker-cache" "$PYTHON" -m PyInstaller \
    --noconfirm $CLEAN_FLAG \
    --distpath "$DIST_DIR" \
    --workpath "$ROOT/target/device-worker-build" \
    "$ROOT/workers/device-worker/worker.spec"

printf '%s\n' "$CURRENT_STAMP" > "$STAMP_FILE"
