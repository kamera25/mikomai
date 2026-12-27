---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: network-instance-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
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
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- network-instance
- yamaha
- vrf
- evpn
- vxlan
- bridge
- fdb
- rtx
- network
- instances
- cmdref
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: network-instance | Mode: repo]
[OpenConfig: /network-instances/network-instance]
[ParentIndex: openconfig/network-instance/INDEX.md]

# Yamaha RTX Network Instances (VRF / L2 / L3 / EVPN) (cmdref)

## 共通概念
- OpenConfig領域: Network Instances (VRF / L2 / L3 / EVPN) (/network-instances/network-instance)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### command_1
- mode: `admin_config`
```config
bridge member bridge_interface interface interface [...]
no bridge member bridge_interface [interface ...]
```

### bridge learning bridge_interface switch
- mode: `admin_config`
```config
bridge learning bridge_interface switch
no bridge learning bridge_interface [switch]
```

### bridge learning bridge_interface timer time
- mode: `admin_config`
```config
bridge learning bridge_interface timer time
no bridge learning bridge_interface timer [time]
```

### command_4
- mode: `admin_config`
```config
bridge learning bridge_interface static mac_address interface
no bridge learning bridge_interface static mac_address [interface]
```

