---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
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
- yamaha
parameters: []
constraints:
- id: yamaha-ospf-requires-router-id
  kind: requires
  severity: warning
  when: ospf use on
  target: ospf router id
  reason: OSPF有効化時は ospf router id の明示設定を推奨
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=OSPF]/ospfv2/areas/area]
[ParentIndex: openconfig/ospf/INDEX.md]

# yamaha — OSPFv2 / OSPFv3 IR

## 共通概念
- Yamaha RTXでのOSPFv2有効化とエリア割当

## 制約ルール (IR Validation)
- [warning] `yamaha-ospf-requires-router-id` (requires): when `ospf use on` -> `ospf router id` — OSPF有効化時は ospf router id の明示設定を推奨

## コマンドテンプレート
### OSPFv2基本
- mode: `admin_config`
```config
ospf use on
ospf router id {{router_id}}
ospf area {{area_id}} {{network_cidr}}
```
