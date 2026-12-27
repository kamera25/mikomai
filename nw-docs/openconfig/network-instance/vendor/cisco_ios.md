---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: network-instance-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst / ISR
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
- cisco_ios
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: network-instance | Mode: repo]
[OpenConfig: /network-instances/network-instance]
[ParentIndex: openconfig/network-instance/INDEX.md]

# cisco_ios — Network Instances (VRF / L2 / L3 / EVPN) IR

## 共通概念
- VRF / ルーティングテーブル / ARP・MAC学習テーブル確認

## コマンドテンプレート
### 経路・ARP・MAC確認
- mode: `exec`
```config
show ip route
show arp
show mac address-table
```
