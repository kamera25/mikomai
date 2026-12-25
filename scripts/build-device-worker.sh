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
PYINSTALLER_CONFIG_DIR="$ROOT/target/device-worker-cache" "$PYTHON" -m PyInstaller \
    --noconfirm --clean \
    --distpath "$DIST_DIR" \
    --workpath "$ROOT/target/device-worker-build" \
    "$ROOT/workers/device-worker/worker.spec"
