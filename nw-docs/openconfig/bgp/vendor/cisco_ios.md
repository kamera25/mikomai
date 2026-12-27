---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: ISR / ASR / Catalyst
domain: bgp
category: configuration
command_type: ir_reference
openconfig_paths:
- /network-instances/network-instance/protocols/protocol[identifier=BGP]/bgp/neighbors/neighbor
yang_modules:
- bgp/openconfig-bgp-common-multiprotocol.yang
- bgp/openconfig-bgp-common-structure.yang
- bgp/openconfig-bgp-common.yang
- bgp/openconfig-bgp-errors.yang
- bgp/openconfig-bgp-global.yang
parent_index: openconfig/bgp/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- bgp
- neighbor
- peer-group
- as-number
- route-reflector
- ebgp
- ibgp
- asn
- 自律システム
- cisco_ios
parameters:
- name: asn
  type: int
  required: true
  min: 1
  max: 4294967295
constraints:
- id: cisco-bgp-requires-remote-as
  kind: requires
  severity: warning
  when: ^router bgp\s+\d+
  target: neighbor\s+\S+\s+remote-as\s+\d+
  reason: BGPピア確立には neighbor <ip> remote-as <asn> が必要
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=BGP]/bgp/neighbors/neighbor]
[ParentIndex: openconfig/bgp/INDEX.md]

# cisco_ios — Border Gateway Protocol (BGP) IR

## 共通概念
- BGP AS番号・ネイバー・remote-as設定

## パラメータ制約
- `asn`: type=int, required, range=1..4294967295

## 制約ルール (IR Validation)
- [warning] `cisco-bgp-requires-remote-as` (requires): when `^router bgp\s+\d+` -> `neighbor\s+\S+\s+remote-as\s+\d+` — BGPピア確立には neighbor <ip> remote-as <asn> が必要

## コマンドテンプレート
### BGP基本
- mode: `config-router`
```config
router bgp {{asn}}
 neighbor {{neighbor_ip}} remote-as {{remote_asn}}
```
