---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: network-instance-furukawa_fitelnet
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 FX201 FX310
domain: network-instance
category: configuration
command_type: ir_reference
openconfig_paths:
- /network-instances/network-instance
yang_modules:
- network-instance/openconfig-evpn-types.yang
- network-instance/openconfig-evpn.yang
- network-instance/openconfig-network-instance-l2.yang
- network-instance/openconfig-network-instance-l3.yang
- network-instance/openconfig-network-instance-policy.yang
parent_index: openconfig/network-instance/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- vrf
- network-instance
- evpn
- vxlan
- bridge
- fdb
- mac-address-table
- mac table
- l2vpn
- l3vpn
- route-distinguisher
- route-target
- macアドレス
- ルーティングテーブル
- show ip route
- show arp
- arp
- furukawa_fitelnet
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: network-instance | Mode: repo]
[OpenConfig: /network-instances/network-instance]
[ParentIndex: openconfig/network-instance/INDEX.md]

# furukawa_fitelnet — Network Instances (VRF / L2 / L3 / EVPN) IR

## 共通概念
- 経路表・ARP・MACテーブル確認

## コマンドテンプレート
### 経路・ARP確認
- mode: `exec`
```config
show ip route
show arp
```
