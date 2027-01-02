#!/usr/bin/env bash
# Unified regression & E2E verification script for Mikomai.
#
# Usage:
#   bash scripts/all-test.sh              # Unit checks + live CLI --debug-jsonl checks (incl. MAC table)
#   bash scripts/all-test.sh --skip-live  # Deterministic unit/build checks only
#   bash scripts/all-test.sh --full       # Also runs .agents/skills/mikomai-regression/scripts/run_regression.sh
set -u

repo_root="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$repo_root" || exit 2

skip_live=0
run_full=0
for arg in "$@"; do
  case "$arg" in
    --skip-live) skip_live=1 ;;
    --full) run_full=1 ;;
    -h|--help)
      sed -n '2,8p' "$0"
      exit 0
      ;;
    *)
      printf 'Unknown option: %s\n' "$arg" >&2
      exit 2
      ;;
  esac
done

passed=0
failed=0
skipped=0

run_case() {
  local name="$1"
  shift
  printf '\n=== [%s] ===\n' "$name"
  if "$@"; then
    printf 'PASS: %s\n' "$name"
    passed=$((passed + 1))
  else
    printf 'FAIL: %s\n' "$name"
    failed=$((failed + 1))
  fi
}

skip_case() {
  local name="$1"
  local reason="$2"
  printf '\n=== [%s] ===\nSKIP: %s\n' "$name" "$reason"
  skipped=$((skipped + 1))
}

verify_mac_table_cli() {
  local jsonl="/tmp/mikomai-all-test-mac.jsonl"
  local stderr="/tmp/mikomai-all-test-mac.stderr"
  npm run --silent cli -- chat "NakaokuGW のMACアドレステーブルを教えて" --debug-jsonl > "$jsonl" 2> "$stderr"
  local status=$?
  if [ "$status" -ne 0 ]; then
    printf 'CLI exited with %d\n' "$status" >&2
    tail -n 20 "$stderr" >&2 || true
    tail -n 10 "$jsonl" >&2 || true
    return 1
  fi
  python3 - "$jsonl" <<'PY'
import json
import re
import sys

path = sys.argv[1]
records = []
with open(path, encoding="utf-8") as f:
    for lineno, line in enumerate(f, 1):
        line = line.strip()
        if not line:
            continue
        try:
            records.append(json.loads(line))
        except json.JSONDecodeError as e:
            print(f"Invalid JSON on line {lineno}: {e}", file=sys.stderr)
            sys.exit(1)

if not records:
    print("No JSONL records produced", file=sys.stderr)
    sys.exit(1)

core_responses = [r for r in records if r.get("kind") == "core_response"]
if not core_responses:
    print("Missing core_response record", file=sys.stderr)
    sys.exit(1)

final = core_responses[-1].get("payload", {})
final_status = final.get("status")
final_text = final.get("text", "")
if not isinstance(final_text, str):
    print(f"Unexpected core_response text: {final_text!r}", file=sys.stderr)
    sys.exit(1)

if "device observation requires a registered target" in final_text:
    print("Regression: device observation requires a registered target", file=sys.stderr)
    sys.exit(1)

if final_status != 0:
    print(f"core_response status={final_status}: {final_text}", file=sys.stderr)
    sys.exit(1)

# Reject Cisco show mac address-table guessed on Yamaha.
for r in records:
    if r.get("kind") == "llm_response":
        ok = (r.get("payload", {}).get("result") or {}).get("Ok", "")
        if isinstance(ok, str) and "show mac address-table" in ok:
            print("Regression: LLM guessed Cisco 'show mac address-table'", file=sys.stderr)
            sys.exit(1)

# Verify Markdown table structure (header + separator row with pipes and dashes).
lines = final_text.splitlines()
has_table_sep = any(
    "|" in line and re.search(r"\|?\s*:?-{3,}:?\s*\|", line)
    for line in lines
)
if not has_table_sep:
    print("Missing Markdown table separator row in response:\n" + final_text, file=sys.stderr)
    sys.exit(1)

macs = re.findall(r"\b(?:[0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}\b", final_text)
if not macs:
    print("No MAC addresses found in response:\n" + final_text, file=sys.stderr)
    sys.exit(1)

print(f"Verified {len(macs)} MAC address entries in Markdown table ({len(records)} JSONL records).")
PY
}

verify_mac_table_diagram_cli() {
  local jsonl="/tmp/mikomai-all-test-mac-diagram.jsonl"
  local stderr="/tmp/mikomai-all-test-mac-diagram.stderr"
  npm run --silent cli -- chat "NakaokuGW のMACアドレステーブルを元に、接続されている端末のネットワーク図を書いて" --debug-jsonl > "$jsonl" 2> "$stderr"
  local status=$?
  if [ "$status" -ne 0 ]; then
    printf 'CLI exited with %d\n' "$status" >&2
    tail -n 20 "$stderr" >&2 || true
    tail -n 10 "$jsonl" >&2 || true
    return 1
  fi
  python3 - "$jsonl" <<'PY'
import base64
import json
import re
import sys

path = sys.argv[1]
records = []
with open(path, encoding="utf-8") as f:
    for lineno, line in enumerate(f, 1):
        line = line.strip()
        if not line:
            continue
        try:
            records.append(json.loads(line))
        except json.JSONDecodeError as e:
            print(f"Invalid JSON on line {lineno}: {e}", file=sys.stderr)
            sys.exit(1)

if not records:
    print("No JSONL records produced", file=sys.stderr)
    sys.exit(1)

observations = []
for r in records:
    if r.get("kind") == "agent_event" and isinstance(r.get("payload"), dict):
        p = r["payload"]
        if p.get("event_type") == "observation":
            src = (p.get("evidence") or {}).get("source") or {}
            observations.append((src.get("tool"), src.get("target"), src.get("success")))

if ("get_state", "NakaokuGW", True) not in observations:
    print(f"Missing successful get_state observation for NakaokuGW: {observations}", file=sys.stderr)
    sys.exit(1)

if not any(tool == "self_network_nwdiag" and ok is True for tool, _, ok in observations):
    print(f"Missing successful self_network_nwdiag observation: {observations}", file=sys.stderr)
    sys.exit(1)

core_responses = [r for r in records if r.get("kind") == "core_response"]
if not core_responses:
    print("Missing core_response record", file=sys.stderr)
    sys.exit(1)

final = core_responses[-1].get("payload", {})
final_status = final.get("status")
final_text = final.get("text", "")
if final_status != 0 or not isinstance(final_text, str):
    print(f"core_response status={final_status}: {final_text}", file=sys.stderr)
    sys.exit(1)

m = re.match(r"^!\[[^\]]*\]\(data:image/svg\+xml;base64,([A-Za-z0-9+/=]+)\)$", final_text.strip())
if not m:
    print("Expected base64 SVG Markdown image in response:\n" + final_text[:500], file=sys.stderr)
    sys.exit(1)

svg = base64.b64decode(m.group(1)).decode("utf-8", errors="replace")
if "NakaokuGW" not in svg:
    print("Generated SVG does not contain NakaokuGW", file=sys.stderr)
    sys.exit(1)

macs = re.findall(r"\b(?:[0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}\b", svg)
if not macs:
    print("Generated SVG does not contain any MAC addresses", file=sys.stderr)
    sys.exit(1)

print(f"Verified SVG network diagram ({len(svg)} bytes, {len(macs)} MAC entries, {len(records)} JSONL records).")
PY
}

verify_up_interfaces_cli() {
  local jsonl="/tmp/mikomai-all-test-up-interfaces.jsonl"
  local stderr="/tmp/mikomai-all-test-up-interfaces.stderr"
  npm run --silent cli -- chat "NakaokuGW でUpになっているインターフェースを教えて" --debug-jsonl > "$jsonl" 2> "$stderr"
  local status=$?
  if [ "$status" -ne 0 ]; then
    printf 'CLI exited with %d\n' "$status" >&2
    tail -n 20 "$stderr" >&2 || true
    tail -n 10 "$jsonl" >&2 || true
    return 1
  fi
  python3 - "$jsonl" <<'PY'
import json
import sys

path = sys.argv[1]
records = []
with open(path, encoding="utf-8") as f:
    for lineno, line in enumerate(f, 1):
        line = line.strip()
        if not line:
            continue
        try:
            records.append(json.loads(line))
        except json.JSONDecodeError as e:
            print(f"Invalid JSON on line {lineno}: {e}", file=sys.stderr)
            sys.exit(1)

if not records:
    print("No JSONL records produced", file=sys.stderr)
    sys.exit(1)

if any(r.get("kind") == "failed" for r in records):
    print("Unexpected failed event in JSONL output", file=sys.stderr)
    sys.exit(1)

graph_states = [
    r.get("payload", {})
    for r in records
    if r.get("kind") == "interface_graph_state"
    and r.get("payload", {}).get("device") == "NakaokuGW"
]
if not graph_states:
    print("Missing interface_graph_state record for NakaokuGW", file=sys.stderr)
    sys.exit(1)

canonical = graph_states[-1].get("canonical", {})
interfaces = canonical.get("interfaces") or []
up_names = [
    iface.get("name")
    for iface in interfaces
    if isinstance(iface, dict) and iface.get("status") == "up" and iface.get("name")
]
if not up_names:
    print(f"No up interfaces observed in canonical state: {interfaces}", file=sys.stderr)
    sys.exit(1)

core_responses = [r for r in records if r.get("kind") == "core_response"]
if not core_responses:
    print("Missing core_response record", file=sys.stderr)
    sys.exit(1)

final = core_responses[-1].get("payload", {})
final_status = final.get("status")
final_text = final.get("text", "")
if final_status != 0 or not isinstance(final_text, str) or not final_text.strip():
    print(f"Invalid core_response: {final!r}", file=sys.stderr)
    sys.exit(1)

missing = [name for name in up_names if name not in final_text]
if missing:
    print(f"Missing up interfaces {missing} in response:\n{final_text}", file=sys.stderr)
    sys.exit(1)

print(f"Verified up interfaces {up_names} in response ({len(records)} JSONL records).")
PY
}

verify_baseline_f220_cli() {
  local jsonl="/tmp/mikomai-all-test-f220.jsonl"
  local stderr="/tmp/mikomai-all-test-f220.stderr"
  npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl > "$jsonl" 2> "$stderr"
  local status=$?
  if [ "$status" -ne 0 ]; then
    printf 'CLI exited with %d\n' "$status" >&2
    tail -n 20 "$stderr" >&2 || true
    return 1
  fi
  python3 - "$jsonl" <<'PY'
import json
import sys

path = sys.argv[1]
records = []
with open(path, encoding="utf-8") as f:
    for lineno, line in enumerate(f, 1):
        line = line.strip()
        if not line:
            continue
        records.append(json.loads(line))

core_responses = [r for r in records if r.get("kind") == "core_response"]
if not core_responses:
    print("Missing core_response record", file=sys.stderr)
    sys.exit(1)

final = core_responses[-1].get("payload", {})
text = final.get("text", "")
if final.get("status") != 0 or not isinstance(text, str) or not text.strip():
    print(f"Invalid F220 response: {final!r}", file=sys.stderr)
    sys.exit(1)

for needle in ("Fitelnet", "vlan-id"):
    if needle not in text:
        print(f"Missing expected marker '{needle}' in F220 response", file=sys.stderr)
        sys.exit(1)

print(f"Verified F220 baseline response ({len(records)} JSONL records).")
PY
}

run_improved_prompt_cli() {
  local id="$1"
  local prompt="$2"
  local jsonl="/tmp/mikomai-all-test-prompt-${id}.jsonl"
  local stderr="/tmp/mikomai-all-test-prompt-${id}.stderr"
  printf 'Prompt: %s\n' "$prompt"
  printf 'Logs: %s (stderr: %s)\n' "$jsonl" "$stderr"
  npm run --silent cli -- chat "$prompt" --debug-jsonl > "$jsonl" 2> "$stderr"
}

# Prompts accumulated during prior agent/planner/response improvements.
# Executed as-is without response evaluation for now.
IMPROVED_PROMPTS=(
  "ipv6_config|NakaokuGW に設定されているIPv6アドレスとIPv6関連インターフェース設定を読み取り専用で確認し、インターフェースごとに報告してください。設定変更はしないでください。"
  "routing_v4_v6|NakaokuGW の現在のルーティングテーブル（IPv4/IPv6）とデフォルトルートの状態を確認してください。"
  "default_routes|NakaokuGW のIPv4とIPv6のデフォルトルートを読み取り専用で確認し、ゲートウェイまたは経路先を報告してください。"
  "arp_ndp_summary|NakaokuGW のARPテーブルおよびIPv6近隣探索（NDP）エントリの状態を確認して要約してください。"
  "arp_ndp_neighbors|NakaokuGW の ARP / NDP テーブルを確認し、現在認識されている隣接デバイス（IPアドレス、MACアドレス、インターフェース、状態）の一覧を教えてください。"
  "arp_ndp_dual_stack|ARP テーブルと NDP ネイバーテーブルを実機から取得し、同一の MAC アドレスが IPv4 と IPv6 の両方で観測されている端末を比較して"
  "system_resources|NakaokuGW のバージョン情報、稼働時間（uptime）、CPU・メモリ等のリソース状況を確認してください。"
  "uptime|NakaokuGW のuptimeを教えて"
  "vlan_config|NakaokuGW の現在のVLAN設定と、VLANが割り当てられているLANインターフェースを読み取り専用で確認してください。設定変更はしないでください。"
  "ipv6_ra_dhcpv6|NakaokuGW のLAN1におけるIPv6 Router Advertisement（RA）とDHCPv6サーバーの現在の設定を読み取り専用で確認してください。設定変更はしないでください。"
  "ipv6_filter_order|NakaokuGWのLAN2に適用されているIPv6受信・送信フィルターIDを読み取り専用で確認し、順番も含めて報告してください。"
  "ipip_tunnel|NakaokuGW のIPIPトンネル1の現在の稼働状態と対向エンドポイントを読み取り専用で確認してください。"
  "lan1_port_status|NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態と、リンクアップしているポートの速度・デュプレックスを読み取り専用で確認してください。"
  "port_diagram|NakaokuGW のポート収容図を書いて"
  "port_diagram_with_ip|NakaokuGW のポート収容図に今のIPアドレスを追加して書いて"
  "port_diagram_lan1|NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態と、リンクアップしているポートの速度・デュプレックスをまとめてポート収容図を作ってください"
  "mac_diagram_with_ip|NakaokuGW のMACアドレステーブルを元に、接続されている端末のIPアドレスを追記したネットワーク図を書いて"
  "mac_arp_correlate|NakaokuGW の MAC アドレステーブルと ARP テーブルを実機から取得し、LAN1 の各収容ポートに接続されている端末を MAC アドレス・IP アドレス・VLAN の対応表にまとめて、両テーブル間で一致しないエントリがないか確認して"
  "env_and_counters|NakaokuGW の環境情報（CPU 使用率・メモリ使用率・起動時刻・シリアル番号）と LAN1/LAN2 の送受信パケット数およびエラー・オーバーフローカウンタを実機から取得し、現在の負荷や運用上の異常の有無を実測値に基づいて評価して"
  "dhcp_arp_range|NakaokuGW の現在の設定から DHCP サーバーの配布アドレス範囲と LAN1 の IP アドレスを読み取り、実機の ARP テーブルに載っている 192.0.2.0/24 の端末がその配布範囲内に収まっているか、範囲外のアドレスがないか実測値で確認して"
  "routing_arp_ndp_check|NakaokuGW のルーティングテーブルと IPv6 設定を実機から取得し、デフォルトゲートウェイおよび各宛先ネットワークの出力インターフェースとネクストホップを整理したうえで、ARP および NDP の実測エントリと整合しているか確認して"
  "health_check|NakaokuGW の現在の運用健全性を総合点検してください。実機から (1) 機種・OS/ファームウェアバージョン・稼働時間およびCPU/メモリリソース状況、(2) 全物理・論理インターフェースのリンク状態・エラーカウンタとIPv4/IPv6アドレス割り当て、(3) IPv4/IPv6ルーティングテーブルとデフォルトゲートウェイ、および (4) ARP/NDPテーブルによる近隣機器の到達状況 を確認し、設定と実稼働状態の整合性や異常兆候の有無を整理して報告してください。設定変更は絶対に行わないでください。"
  "tcp_port_compare|NakaokuGW の22/tcpと443/tcpをチェックし結果を比較して"
  "external_ping_stats|8.8.8.8への疎通を調べて、送信数と受信数、損失率を教えてください"
)

# 1. Deterministic Rust unit tests
run_case "Vendor driver & Yamaha interface command policy" \
  cargo test -p mikomai-vendors

run_case "Core invalid_input tool error asks user" \
  cargo test -p mikomai-core invalid_input_tool_error_asks_user_instead_of_failing

run_case "Executor target fallback (args.device)" \
  cargo test -p mikomai-app device_observation_falls_back_to_args_device_when_target_is_omitted

run_case "Router canonicalization & Yamaha MAC table parser" \
  cargo test -p mikomai-adapters router_canonicalization::tests

run_case "Core agent planner tests" \
  cargo test -p mikomai-core agent::tests

run_case "Core plotter tests" \
  cargo test -p mikomai-core plotter::tests

# 2. macOS Core build (includes ChatMarkdownParser GFM table support)
run_case "macOS MikomaiDesktopCore build" \
  bash -c 'cd mikomai-desktop-mac && swift build --target MikomaiDesktopCore'

# 3. Live CLI --debug-jsonl E2E verification
if [ "$skip_live" -eq 1 ]; then
  skip_case "Live CLI MAC table (--debug-jsonl)" "--skip-live specified"
  skip_case "Live CLI MAC table network diagram (--debug-jsonl)" "--skip-live specified"
  skip_case "Live CLI Up interfaces (--debug-jsonl)" "--skip-live specified"
  skip_case "Live CLI F220 baseline (--debug-jsonl)" "--skip-live specified"
  for entry in "${IMPROVED_PROMPTS[@]}"; do
    id="${entry%%|*}"
    skip_case "Live CLI prompt: ${id} (no evaluation)" "--skip-live specified"
  done
else
  run_case "Live CLI MAC table (--debug-jsonl)" verify_mac_table_cli
  run_case "Live CLI MAC table network diagram (--debug-jsonl)" verify_mac_table_diagram_cli
  run_case "Live CLI Up interfaces (--debug-jsonl)" verify_up_interfaces_cli
  run_case "Live CLI F220 baseline (--debug-jsonl)" verify_baseline_f220_cli
  for entry in "${IMPROVED_PROMPTS[@]}"; do
    id="${entry%%|*}"
    prompt="${entry#*|}"
    run_case "Live CLI prompt: ${id} (no evaluation)" run_improved_prompt_cli "$id" "$prompt"
  done
fi

# 4. Optional full workspace regression suite
if [ "$run_full" -eq 1 ]; then
  run_case "Full regression suite" bash .agents/skills/mikomai-regression/scripts/run_regression.sh
fi

printf '\nall-test summary: %d passed, %d failed, %d skipped\n' "$passed" "$failed" "$skipped"
if [ "$failed" -ne 0 ]; then
  exit 1
fi
