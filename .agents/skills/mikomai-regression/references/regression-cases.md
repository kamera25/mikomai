# Mikomai regression baseline

This is the current portable Swift/FFI migration baseline. The cases are test contracts, not a proposed redesign. A future change that intentionally alters one of these behaviors requires an explicit baseline update.

| Priority | Case | Expected behavior | Automated check |
| --- | --- | --- | --- |
| P0 | Approval hash and claim gate | Exact plan hash is required and a claimed plan cannot be claimed twice | `approval_boundary::tests::ffi_boundary_requires_matching_approval_and_claims_execution_once` |
| P0 | Durable execution claim | A consumed operation id is persisted and remains consumed after runtime reinitialization | `approved_write_claim_survives_runtime_reinitialization` |
| P1 | MAC normalization | Cisco dotted and short colon MACs normalize to lowercase colon notation; local ARP requires explicit local intent | `dispatch::tests::canonicalizes_legacy_arp_mac_shortcut_targets` |
| P1 | Device observation target fallback | Omitting top-level `target` while supplying `parameters.device` still dispatches to the registered device instead of failing with `device observation requires a registered target` | `device_observation_falls_back_to_args_device_when_target_is_omitted` |
| P1 | Yamaha MAC table canonicalization | `show status switching-hub macaddress` parses deterministically into `mac_entry` with default `vrf="global"`, `vlan=1`, and rejects truncated port entry counts | `router_canonicalization::tests::canonicalizes_yamaha_mac_address_cache_with_default_vrf_and_vlan`, `router_canonicalization::tests::rejects_truncated_yamaha_mac_address_cache` |
| P1 | NakaokuGW MAC table CLI E2E | `NakaokuGW のMACアドレステーブルを教えて` completes with `core_response.payload.status == 0`, does not guess Cisco `show mac address-table`, and outputs a Markdown table containing MAC addresses | `bash scripts/all-test.sh` |
| P1 | Yamaha all-interface Up check CLI E2E | `NakaokuGW でUpになっているインターフェースを教えて` executes `all_commands` (`show status lan1..lan3`, `show status wan1`), canonicalizes Graph state, completes with `core_response.payload.status == 0`, and lists every observed `up` interface; invalid IF names still fail with `VendorError::invalid_interface` and turn into `AskingHuman` | `bash scripts/all-test.sh`, `mikomai_vendors::tests::driver_commands_and_yamaha_lan_validation_work`, `application::tests::invalid_input_tool_error_asks_user_instead_of_failing` |
| P1 | Planner schema restriction | MAC lookup schema limits the allowed tools and pins the canonical MAC value | `planner::tests::narrows_mac_lookup_schema_to_arp_and_optional_reachability_tools` |
| P1 | Choice continuation | User choice preserves the task id and goal, adds human evidence, and continues to the next safety tool | `choice_resume_keeps_agent_task_and_continues_to_the_next_tool` |
| P1 | Ping/Trace results and greeting presentation | Ping and Trace use their own completion label and result link; `trace <IP>` selects the traceroute FastRouter; output stays in the right pane across reopening; greetings do not inherit a result link or Agent card | `./mikomai-desktop-mac/test-core.sh --filter ExecutionTerminalPresentationTests`, `dispatch::tests::fast_router_requires_a_complete_unambiguous_command`, and `./mikomai-desktop-mac/test-execution-queue.sh` |
| P1 | DHCP preview | Prepare request returns a bounded preview and never sends a packet | `network::packet::tests::dhcp_request_preview_is_valid_and_never_exposes_identity_or_transmits` |
| P2 | Tool failure remains failure | A failed tool result cannot become success evidence or a successful final answer | `application::tests::failed_tool_result_cannot_become_success_evidence_or_final_answer` |
| P3 | F220 VLAN CLI answer | Exit 0; answer uses Fitelnet VLAN documentation, cites Access VLAN source, and filters out Cisco decoys | `npm run cli -- chat "F220のVLAN設定方法を教えて"` plus marker checks |
| P1 | Graph neighbor traversal | `graph_neighbors` traverses persisted `peer_lldp` and `l3_adjacent` edges across devices, distinguishes confidence, and reports `unresolved_peer` for unregistered LLDP neighbors | `mikomai_adapters::graph::tests::resolver_and_neighbors_traverse_multi_hop` |
| P1 | Graph endpoint location | `locate_endpoint` resolves IP/MAC (`198.51.100.20` / `00:00:5e:00:53:20`) across ARP -> `mac_entry` -> LLDP to identify the edge access port | `mikomai_adapters::graph::tests::locate_endpoint_follows_arp_mac_and_lldp` |
| P2 | Graph path and impact analysis | `graph_path` computes hop-by-hop routes with missing-hop reporting; `graph_impact` identifies devices/endpoints unreachable if a device or interface fails | `mikomai_adapters::graph::tests::path_and_impact_traverse_resolved_topology` |
| P2 | Graph soft invalidation | Replacing a device observation sets removed edges to `valid = 0` so stale links disappear from default traversals while remaining auditable | `mikomai_adapters::graph::tests::soft_invalidation_hides_removed_edges` |

## Scope limits

The Rust workspace suite includes fake and loopback transport checks. The real E5 smoke separately initializes multilingual E5, indexes the F220 documents, and checks vendor filtering and citations. CLI validates the configured local model/RAG path; it does not prove Swift UI behavior or real-device reachability/configuration. Those remain unverified unless tested on a specifically authorized device.
