---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: vlan-furukawa_fitelnet
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 FX201 FX310
domain: vlan
category: configuration
command_type: ir_reference
openconfig_paths:
- /network-instances/network-instance/vlans/vlan
- /interfaces/interface/ethernet/switched-vlan/config/access-vlan
- /interfaces/interface/ethernet/switched-vlan/config/trunk-vlans
yang_modules:
- vlan/openconfig-vlan-types.yang
- vlan/openconfig-vlan.yang
parent_index: openconfig/vlan/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- vlan
- trunk
- access
- switchport
- native vlan
- vlan-id
- 802.1q
- dot1q
- tagged
- untagged
- channel-group
- トランク
- アクセスポート
- タグ
- スイッチポート
- furukawa_fitelnet
parameters:
- name: interface_num
  type: string
  required: true
  pattern: ^\d+/\d+$
  example: 1/1
- name: subinterface_num
  type: int
  required: true
  min: 1
  max: 4094
- name: vlan_id
  type: int
  required: true
  min: 1
  max: 4094
- name: channel_group_num
  type: int
  required: false
  min: 1
  max: 4096
constraints:
- id: fitelnet-vlan-id-range
  kind: param_range
  severity: error
  when: vlan-id\s+(\d+)
  min: 1
  max: 4094
  reason: Fitelnet VLAN ID は 1..4094 の範囲であること
- id: fitelnet-vlan-ifnum-pattern
  kind: param_pattern
  severity: error
  when: interface\s+GigaEthernet\s+([^\s.]+)
  target: ^\d+/\d+$
  reason: 'GigaEthernet の物理ポート番号は スラッシュ形式(例: 1/1) で指定すること'
- id: fitelnet-trunk-requires-channel-group
  kind: requires
  severity: warning
  when: interface\s+GigaEthernet\s+\d+/\d+\.\d+
  target: channel-group\s+\d+
  reason: Fitelnet Trunk サブインターフェースは通常 channel-group の指定を伴う
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: vlan | Mode: repo]
[OpenConfig: /network-instances/network-instance/vlans/vlan, /interfaces/interface/ethernet/switched-vlan/config/access-vlan, /interfaces/interface/ethernet/switched-vlan/config/trunk-vlans]
[ParentIndex: openconfig/vlan/INDEX.md]

# furukawa_fitelnet — VLAN Switching (Access / Trunk) IR

## 共通概念
- Trunk VLAN はサブインターフェース GigaEthernet <num>.<subid> に vlan-id と channel-group を指定
- Access VLAN は物理インターフェースへ vlan-id を設定し、interface_num はスラッシュ形式(例: 1/1)のみ抽出

## パラメータ制約
- `interface_num`: type=string, required, pattern=`^\d+/\d+$`
- `subinterface_num`: type=int, required, range=1..4094
- `vlan_id`: type=int, required, range=1..4094
- `channel_group_num`: type=int, range=1..4096

## 制約ルール (IR Validation)
- [error] `fitelnet-vlan-id-range` (param_range): when `vlan-id\s+(\d+)` — Fitelnet VLAN ID は 1..4094 の範囲であること
- [error] `fitelnet-vlan-ifnum-pattern` (param_pattern): when `interface\s+GigaEthernet\s+([^\s.]+)` -> `^\d+/\d+$` — GigaEthernet の物理ポート番号は スラッシュ形式(例: 1/1) で指定すること
- [warning] `fitelnet-trunk-requires-channel-group` (requires): when `interface\s+GigaEthernet\s+\d+/\d+\.\d+` -> `channel-group\s+\d+` — Fitelnet Trunk サブインターフェースは通常 channel-group の指定を伴う

## コマンドテンプレート
### Trunk VLAN
- mode: `config-if`
```config
interface GigaEthernet {{interface_num}}.{{subinterface_num}}
 vlan-id {{vlan_id}}
 channel-group {{channel_group_num}}
 exit
```

### Access VLAN
- mode: `config-if`
```config
interface GigaEthernet {{interface_num}}
 vlan-id {{vlan_id}}
 exit
```
