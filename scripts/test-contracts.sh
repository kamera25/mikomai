#!/bin/sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT"

SKIP_BUILD="${MIKOMAI_SKIP_BUILD:-0}"
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        *) printf 'Unknown option: %s\n' "$arg" >&2; exit 2 ;;
    esac
done

AUTO_CLEAN=0
if [ -n "${MIKOMAI_CONTRACT_RESULTS_DIR:-}" ]; then
    RESULTS="$MIKOMAI_CONTRACT_RESULTS_DIR"
else
    RESULTS="$(mktemp -d "${TMPDIR:-/tmp}/mikomai-test-contracts.XXXXXX")"
    AUTO_CLEAN=1
fi
cleanup() {
    if [ "$AUTO_CLEAN" = "1" ] && [ "${MIKOMAI_KEEP_CONTRACT_RESULTS:-0}" != "1" ]; then
        rm -rf "$RESULTS"
    else
        printf 'Contract results: %s\n' "$RESULTS"
    fi
}
trap cleanup EXIT HUP INT TERM
mkdir -p "$RESULTS"

OS="$(uname -s)"
case "$OS" in
    Darwin) export DYLD_LIBRARY_PATH="$ROOT/target/debug${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}" ;;
    MINGW*|MSYS*|CYGWIN*) export PATH="$ROOT/target/debug${PATH:+:$PATH}" ;;
    *) export LD_LIBRARY_PATH="$ROOT/target/debug${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ;;
esac
export DOTNET_ROLL_FORWARD="${DOTNET_ROLL_FORWARD:-Major}"

if [ "$SKIP_BUILD" != "1" ]; then
    cargo build --workspace --lib --bin mikomai-cli
fi

LANGUAGES="cli csharp"
MIKOMAI_GRAPH_DB_PATH="$RESULTS/cli-db" "$ROOT/target/debug/mikomai-cli" contract contracts/fixtures/task-lifecycle.json > "$RESULTS/cli.json"
MIKOMAI_GRAPH_DB_PATH="$RESULTS/csharp-db" "${MIKOMAI_DOTNET:-dotnet}" run --project contracts/csharp/Contracts.csproj -- contracts/fixtures/task-lifecycle.json > "$RESULTS/csharp.json"

if [ "$OS" = "Darwin" ] || command -v swift >/dev/null 2>&1; then
    MIKOMAI_GRAPH_DB_PATH="$RESULTS/swift-db" MIKOMAI_CONTRACT_RESULT_PATH="$RESULTS/swift.json" sh mikomai-desktop-mac/test-core.sh --filter TaskContractTests > "$RESULTS/swift.log" 2>&1
    LANGUAGES="$LANGUAGES swift"
fi

# shellcheck disable=SC2086
python3 - "$RESULTS" $LANGUAGES <<'PY'
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
languages = sys.argv[2:]
expected = json.loads(Path('contracts/fixtures/task-lifecycle.expected.json').read_text(encoding='utf-8'))
for language in languages:
    actual = json.loads((root / (language + '.json')).read_text(encoding='utf-8-sig'))
    assert actual == expected, (language, actual)
print(f"PASS {' / '.join(languages)}: matching ordered TaskEvents, Japanese result, callback/query recovery")
PY
