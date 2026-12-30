#!/usr/bin/env bash
set -u

repo_root="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$repo_root" || exit 2

passed=0
failed=0

run_case() {
  local name="$1"
  shift
  printf '\n[%s]\n' "$name"
  if "$@"; then
    printf 'PASS: %s\n' "$name"
    passed=$((passed + 1))
  else
    printf 'FAIL: %s\n' "$name"
    failed=$((failed + 1))
  fi
}

run_case "Rust workspace suite" cargo test --workspace

run_case "Executor args.device fallback for MAC/device observation" \
  cargo test -p mikomai-app device_observation_falls_back_to_args_device_when_target_is_omitted

run_case "Yamaha MAC table canonicalization (vrf=global, vlan=1)" \
  cargo test -p mikomai-adapters router_canonicalization::tests::canonicalizes_yamaha_mac_address_cache_with_default_vrf_and_vlan

run_case "Truncated Yamaha MAC table rejection" \
  cargo test -p mikomai-adapters router_canonicalization::tests::rejects_truncated_yamaha_mac_address_cache

run_case "Greeting and Ping/Traceroute presentation" bash -c '
  ./mikomai-desktop-mac/test-core.sh --filter GreetingPresentationTests &&
  ./mikomai-desktop-mac/test-core.sh --filter ExecutionTerminalPresentationTests
'

run_case "Native probe results and greeting rendering" ./mikomai-desktop-mac/test-execution-queue.sh

run_case "Current F220 RAG-backed CLI answer" bash -c '
  output="$(npm run --silent cli -- chat "F220のVLAN設定方法を教えて")" || exit 1
  printf "%s\n" "$output" | rg -q "Fitelnet"
  printf "%s\n" "$output" | rg -q "vlan-id"
  printf "%s\n" "$output" | rg -q "02-2_make_access_vlan.md"
'

run_case "Fact/intent stale propagation, DAG, and observed_empty" \
  cargo test -p mikomai-store fact_intent::tests

run_case "3-lane intent dispatcher concurrency and write gate" \
  cargo test -p mikomai-app intent_dispatcher::tests

run_case "Hot/Cold card planner guards and episodic card generation" bash -c '
  cargo test -p mikomai-core card_planner_tests &&
  cargo test -p mikomai-app run_coordinator::tests
'

printf '\nRegression summary: %d passed, %d failed\n' "$passed" "$failed"
if [ "$failed" -ne 0 ]; then
  exit 1
fi
