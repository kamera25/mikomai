---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: network-instance-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: network-instance
category: configuration
command_type: configure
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- network-instance
- furukawa_fitelnet
- vrf
- evpn
- vxlan
- bridge
- fdb
- furukawa
- fitelnet
- network
- instances
- cmd
- refe
- ope
- show
- 'interfaces:'
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: network-instance | Mode: repo]
[OpenConfig: /network-instances/network-instance]
[ParentIndex: openconfig/network-instance/INDEX.md]

# Furukawa Fitelnet Network Instances (VRF / L2 / L3 / EVPN) (cmd refe ope)

## 共通概念
- OpenConfig領域: Network Instances (VRF / L2 / L3 / EVPN) (/network-instances/network-instance)
- 抽出コマンドテンプレート数: 13, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show ip vrf [brief | detail] [<VRF名>]
- mode: `exec`
```config
show ip vrf [brief | detail] [<VRF名>]
```

### VRF vrf-A; VPN ID 1; default RD xxxxx:xxxxx
- mode: `config`
```config
VRF vrf-A; VPN ID 1; default RD xxxxx:xxxxx
BGP local AS 64496
```

### Interfaces:
- mode: `config`
```config
Interfaces:
```

### VRF label mode bgp-vpnv4: per-nexthop
- mode: `config`
```config
VRF label mode bgp-vpnv4: per-nexthop
```

### show bridge [< ブリッジグループ番号>]
- mode: `exec`
```config
show bridge [< ブリッジグループ番号>]
```

### show bridge statistics [< ブリッジグループ番号>]
- mode: `exec`
```config
show bridge statistics [< ブリッジグループ番号>]
```

### command_7
- mode: `exec`
```config
show mac-address-table [bridge-group-number < ブリッジグループ番号> | < インタフェース名> <インタフェース番
```

### show mac-address-table summary
- mode: `exec`
```config
show mac-address-table summary
```

### command_9
- mode: `exec`
```config
show mac-address-table lan [vid <VLAN-ID>] [< インタフェース名>] [verbose]
```

### VLAN-ID Address Interface
- mode: `config`
```config
VLAN-ID Address Interface
```

### VLAN-I Address Interface Status
- mode: `config-if`
```config
VLAN-I Address Interface Status
```

### show mac-address-table lan summary
- mode: `exec`
```config
show mac-address-table lan summary
```

### VLAN-ID Dynamic Static
- mode: `config`
```config
VLAN-ID Dynamic Static
```

