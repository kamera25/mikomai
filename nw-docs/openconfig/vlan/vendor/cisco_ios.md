---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: vlan-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst 9300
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
- cisco_ios
parameters:
- name: interface_name
  type: string
  required: true
- name: vlan_id
  type: int
  required: true
  min: 1
  max: 4094
constraints:
- id: cisco-vlan-access-trunk-conflict
  kind: conflicts_with
  severity: error
  when: ^\s*switchport mode access\s*$
  target: ^\s*switchport mode trunk\s*$
  reason: switchport mode access と trunk は同時に有効化できない
- id: cisco-vlan-id-range
  kind: param_range
  severity: error
  when: switchport access vlan\s+(\d+)
  min: 1
  max: 4094
  reason: VLAN ID は 1..4094 の範囲であること
- id: cisco-vlan-access-requires-switchport
  kind: requires
  severity: warning
  when: switchport access vlan\s+\d+
  target: switchport mode access
  reason: Access VLAN指定時は switchport mode access の明示を推奨
- id: cisco-vlan-trunk-encap-note
  kind: requires
  severity: warning
  when: switchport mode trunk
  target: switchport trunk encapsulation
  scope_model: (2960|3560|3750|4500|6500)
  reason: 旧IOS機種では trunk 前に encapsulation dot1q が必要
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: vlan | Mode: repo]
[OpenConfig: /network-instances/network-instance/vlans/vlan, /interfaces/interface/ethernet/switched-vlan/config/access-vlan, /interfaces/interface/ethernet/switched-vlan/config/trunk-vlans]
[ParentIndex: openconfig/vlan/INDEX.md]

# cisco_ios — VLAN Switching (Access / Trunk) IR

## 共通概念
- AccessポートとTrunkポートは同一物理インターフェースで排他
- VLAN ID範囲は 1..4094

## パラメータ制約
- `interface_name`: type=string, required
- `vlan_id`: type=int, required, range=1..4094

## 制約ルール (IR Validation)
- [error] `cisco-vlan-access-trunk-conflict` (conflicts_with): when `^\s*switchport mode access\s*$` -> `^\s*switchport mode trunk\s*$` — switchport mode access と trunk は同時に有効化できない
- [error] `cisco-vlan-id-range` (param_range): when `switchport access vlan\s+(\d+)` — VLAN ID は 1..4094 の範囲であること
- [warning] `cisco-vlan-access-requires-switchport` (requires): when `switchport access vlan\s+\d+` -> `switchport mode access` — Access VLAN指定時は switchport mode access の明示を推奨
- [warning] `cisco-vlan-trunk-encap-note` (requires): when `switchport mode trunk` -> `switchport trunk encapsulation` — 旧IOS機種では trunk 前に encapsulation dot1q が必要

## コマンドテンプレート
### Access VLAN
- mode: `config-if`
```config
interface {{interface_name}}
 switchport mode access
 switchport access vlan {{vlan_id}}
```

### Trunk VLAN
- mode: `config-if`
```config
interface {{interface_name}}
 switchport mode trunk
 switchport trunk allowed vlan {{vlan_id}}
```
