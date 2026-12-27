---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst / ISR
domain: ospf
category: configuration
command_type: ir_reference
openconfig_paths:
- /network-instances/network-instance/protocols/protocol[identifier=OSPF]/ospfv2/areas/area
yang_modules:
- ospf/openconfig-ospf-area-interface.yang
- ospf/openconfig-ospf-area.yang
- ospf/openconfig-ospf-common.yang
- ospf/openconfig-ospf-global.yang
- ospf/openconfig-ospf-policy.yang
parent_index: openconfig/ospf/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- ospf
- ospfv2
- ospfv3
- area
- router-id
- lsa
- lsdb
- エリア
- ネイバー
- cisco_ios
parameters:
- name: process_id
  type: int
  required: true
  min: 1
  max: 65535
constraints:
- id: cisco-ospf-process-range
  kind: param_range
  severity: error
  when: router ospf\s+(\d+)
  min: 1
  max: 65535
  reason: OSPF プロセスIDは 1..65535
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=OSPF]/ospfv2/areas/area]
[ParentIndex: openconfig/ospf/INDEX.md]

# cisco_ios — OSPFv2 / OSPFv3 IR

## 共通概念
- OSPFv2プロセス・エリア・network宣言

## パラメータ制約
- `process_id`: type=int, required, range=1..65535

## 制約ルール (IR Validation)
- [error] `cisco-ospf-process-range` (param_range): when `router ospf\s+(\d+)` — OSPF プロセスIDは 1..65535

## コマンドテンプレート
### OSPFv2基本
- mode: `config-router`
```config
router ospf {{process_id}}
 router-id {{router_id}}
 network {{network}} {{wildcard}} area {{area_id}}
```
