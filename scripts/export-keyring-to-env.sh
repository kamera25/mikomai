#!/usr/bin/env bash
set -euo pipefail

# Export Mikomai credentials from macOS Keychain (`com.mikomai.native.v1`)
# into a `.env` file matching the keys read by `crates/mikomai-adapters/src/secrets.rs`
# when `MIKOMAI_DISABLE_KEYRING=1` or `disableKeyring: true` is active.
#
# Usage:
#   ./scripts/export-keyring-to-env.sh [output_env_path]
#
# Environment overrides:
#   MIKOMAI_ENV_FILE  Default output path if no argument is passed
#   MIKOMAI_DB_PATH   Path to mikomai.sqlite3

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "error: this script requires macOS (security CLI / Keychain)." >&2
  exit 1
fi

if ! command -v security >/dev/null 2>&1; then
  echo "error: macOS 'security' command not found." >&2
  exit 1
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "error: 'python3' command not found." >&2
  exit 1
fi

APP_SUPPORT_DIR="${HOME}/Library/Application Support/Mikomai"
DB_PATH="${MIKOMAI_DB_PATH:-${APP_SUPPORT_DIR}/mikomai.sqlite3}"
OUT_PATH="${1:-${MIKOMAI_ENV_FILE:-${APP_SUPPORT_DIR}/.env}}"
SERVICE="com.mikomai.native.v1"

if [[ ! -f "${DB_PATH}" ]]; then
  echo "error: database not found: ${DB_PATH}" >&2
  exit 1
fi

mkdir -p "$(dirname "${OUT_PATH}")"

TMP_FILE="$(mktemp "$(dirname "${OUT_PATH}")/.mikomai-env.XXXXXX")"
trap 'rm -f "${TMP_FILE}"' EXIT INT TERM
chmod 600 "${TMP_FILE}"

python3 - "${DB_PATH}" "${SERVICE}" "${TMP_FILE}" "${OUT_PATH}" <<'PY'
import json
import os
import sqlite3
import subprocess
import sys

db_path, service, tmp_path, out_path = sys.argv[1:5]

FIELD_MAP = [
    ("password", "PASSWORD"),
    ("enable", "ENABLE_PASSWORD"),
    ("snmp_community", "SNMP_COMMUNITY"),
    ("snmp_auth_pass", "SNMP_AUTH_PASSPHRASE"),
    ("snmp_priv_pass", "SNMP_PRIV_PASSPHRASE"),
]

def normalize_id(raw_id: str) -> str:
    return "".join(ch.upper() if ch.isalnum() else "_" for ch in raw_id)

def format_env_value(value: str) -> str:
    if "'" not in value:
        return f"'{value}'"
    if '"' not in value:
        return f'"{value}"'
    return value

def decode_bundle(raw: str):
    text = raw.strip()
    if not text:
        return None
    if text.startswith("{"):
        return json.loads(text)
    try:
        decoded = bytes.fromhex(text).decode("utf-8")
        if decoded.strip().startswith("{"):
            return json.loads(decoded)
    except ValueError:
        pass
    raise ValueError("unexpected credential format in Keychain entry")

con = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
try:
    rows = con.execute(
        "SELECT id, name FROM connections ORDER BY name, id"
    ).fetchall()
finally:
    con.close()

lines = [
    "# Exported from macOS Keychain (com.mikomai.native.v1) by scripts/export-keyring-to-env.sh",
    "# Do NOT commit this file to git.",
    "",
]

exported_connections = 0
exported_fields = 0
missing_connections = 0

for conn_id, name in rows:
    account = f"{conn_id}:credentials"
    proc = subprocess.run(
        ["security", "find-generic-password", "-s", service, "-a", account, "-w"],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        missing_connections += 1
        print(f"skip: {name} (not found or access denied in Keychain)")
        continue

    try:
        bundle = decode_bundle(proc.stdout)
    except Exception as exc:
        print(f"error: failed to parse entry for {name}: {exc}", file=sys.stderr)
        continue

    if not isinstance(bundle, dict):
        continue

    norm = normalize_id(conn_id)
    conn_lines = []
    for json_key, env_suffix in FIELD_MAP:
        val = bundle.get(json_key)
        if isinstance(val, str) and val != "":
            conn_lines.append(f"MIKOMAI_CRED_{norm}_{env_suffix}={format_env_value(val)}")

    if conn_lines:
        lines.append(f"# {name} ({conn_id})")
        lines.extend(conn_lines)
        lines.append("")
        exported_connections += 1
        exported_fields += len(conn_lines)
    else:
        missing_connections += 1
        print(f"skip: {name} (entry empty)")

with open(tmp_path, "w", encoding="utf-8") as f:
    f.write("\n".join(lines))

os.chmod(tmp_path, 0o600)
os.replace(tmp_path, out_path)

print(
    f"done: exported {exported_fields} field(s) from {exported_connections} connection(s) "
    f"(skipped {missing_connections}) -> {out_path} (mode 600)"
)
PY
