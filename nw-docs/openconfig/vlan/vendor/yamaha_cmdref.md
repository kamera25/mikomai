---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: vlan-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: vlan
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/vlans/vlan
yang_modules:
- vlan/openconfig-vlan-types.yang
- vlan/openconfig-vlan.yang
parent_index: openconfig/vlan/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- vlan
- yamaha
- trunk
- access
- switchport
- native vlan
- vlan-id
- rtx
- switching
- cmdref
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: vlan | Mode: repo]
[OpenConfig: /network-instances/network-instance/vlans/vlan]
[ParentIndex: openconfig/vlan/INDEX.md]

# Yamaha RTX VLAN Switching (Access / Trunk) (cmdref)

## 共通概念
- OpenConfig領域: VLAN Switching (Access / Trunk) (/network-instances/network-instance/vlans/vlan)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### command_1
- mode: `admin_config`
```config
vlan interface/sub_interface 802.1q vid=vid [name=name]
no vlan interface/sub_interface 802.1q
```

### vlan port mapping sw_port vlan_interface
- mode: `admin_config`
```config
vlan port mapping sw_port vlan_interface
no vlan port mapping sw_port [vlan_interface]
```

### command_3
- mode: `admin_config`
```config
vlan interconnect group phys_lan_interface group [group...]
no vlan interconnect group phys_lan_interface [group...]
```

### command_4
- mode: `admin_config`
```config
vlan interconnect log phys_lan_interface type [type]
no vlan interconnect log phys_lan_interface [type [type]]
```

