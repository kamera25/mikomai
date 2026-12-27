---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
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
- yamaha
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=BGP]/bgp/neighbors/neighbor]
[ParentIndex: openconfig/bgp/INDEX.md]

# yamaha — Border Gateway Protocol (BGP) IR

## 共通概念
- Yamaha RTXでのBGP有効化とネイバー設定

## コマンドテンプレート
### BGP基本
- mode: `admin_config`
```config
bgp use on
bgp autonomous-system {{asn}}
bgp neighbor {{neighbor_id}} {{remote_asn}} {{neighbor_ip}}
```
