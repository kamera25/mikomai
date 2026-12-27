---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: vlan-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
domain: vlan
category: configuration
command_type: ir_reference
openconfig_paths:
- /network-instances/network-instance/vlans/vlan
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
- yamaha
parameters:
- name: interface_name
  type: string
  required: true
  example: lan1
- name: sub_id
  type: int
  required: true
  min: 1
  max: 4094
- name: vlan_id
  type: int
  required: true
  min: 1
  max: 4094
constraints:
- id: yamaha-vlan-id-range
  kind: param_range
  severity: error
  when: vid=(\d+)
  min: 1
  max: 4094
  reason: Yamaha IEEE 802.1Q VLAN ID は 1..4094 の範囲であること
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: vlan | Mode: repo]
[OpenConfig: /network-instances/network-instance/vlans/vlan, /interfaces/interface/ethernet/switched-vlan/config/trunk-vlans]
[ParentIndex: openconfig/vlan/INDEX.md]

# yamaha — VLAN Switching (Access / Trunk) IR

## 共通概念
- タグVLANは vlan <if>/<id> 802.1q vid=<vlan_id> で定義し、対応するIPアドレスを設定
- 同一VLAN IDを重複定義しない

## パラメータ制約
- `interface_name`: type=string, required
- `sub_id`: type=int, required, range=1..4094
- `vlan_id`: type=int, required, range=1..4094

## 制約ルール (IR Validation)
- [error] `yamaha-vlan-id-range` (param_range): when `vid=(\d+)` — Yamaha IEEE 802.1Q VLAN ID は 1..4094 の範囲であること

## コマンドテンプレート
### タグVLAN作成
- mode: `admin_config`
```config
vlan {{interface_name}}/{{sub_id}} 802.1q vid={{vlan_id}}
```

### VLAN IF IP設定
- mode: `admin_config`
```config
ip {{interface_name}}/{{sub_id}} address {{ip_address}}/{{prefix_len}}
```
