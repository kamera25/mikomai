---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: network-instance-nec_ix-crm_ver10_11_1_2-bridge_p01
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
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
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- network-instance
- nec_ix
- vrf
- evpn
- vxlan
- bridge
- fdb
- nec
- univerge
- network
- instances
- ブリッジ編
- crm
- ver10
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: network-instance | Mode: repo]
[OpenConfig: /network-instances/network-instance]
[ParentIndex: openconfig/network-instance/INDEX.md]

# NEC UNIVERGE IX Network Instances (VRF / L2 / L3 / EVPN) / 6. ブリッジ編 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Network Instances (VRF / L2 / L3 / EVPN) (/network-instances/network-instance)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 6. ブリッジ編 [1/2]

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### bridge GROUP aging-time TIME
- mode: `config`
```config
bridge GROUP aging-time TIME
no bridge GROUP aging-time [TIME]
```

### bridge GROUP bridge PROTOCOL
- mode: `config`
```config
bridge GROUP bridge PROTOCOL
no bridge GROUP bridge PROTOCOL
```

### bridge GROUP bridge-only PROTOCOL
- mode: `config`
```config
bridge GROUP bridge-only PROTOCOL
no bridge GROUP bridge-only PROTOCOL
```

### bridge ip filter
- mode: `config`
```config
bridge ip filter
```

### bridge ip tcp adjust-mss MSS
- mode: `config`
```config
bridge ip tcp adjust-mss MSS
no bridge ip tcp adjust-mss [MSS]
```

### bridge ipv6 filter
- mode: `config`
```config
bridge ipv6 filter
ACCESS-LIST-NAME SEQUENCE-NUMBER
DIRECTION [suppress-logging]
no bridge ipv6 filter
ACCESS-LIST-NAME SEQUENCE-NUMBER
DIRECTION [suppress-logging]
```

### bridge ipv6 tcp adjust-mss MSS
- mode: `config`
```config
bridge ipv6 tcp adjust-mss MSS
no bridge ipv6 tcp adjust-mss [MSS]
```

### bridge-group GROUP
- mode: `config`
```config
bridge-group GROUP
no bridge-group GROUP
```

### bridge-group GROUP port-protected
- mode: `config`
```config
bridge-group GROUP port-protected
no bridge-group GROUP port-protected
```

### bridge-group GROUP port-table-size SIZE
- mode: `config`
```config
bridge-group GROUP port-table-size SIZE
no bridge-group GROUP port-table-size
```

### bridge irb enable
- mode: `config`
```config
bridge irb enable
no bridge irb enable
```

### bridge GROUP table-size SIZE
- mode: `config`
```config
bridge GROUP table-size SIZE
bridge GROUP table-size unlimited
no bridge GROUP table-size {SIZE | unlimited}
```

### show bridge [GROUP] [INTERFACE]
- mode: `exec`
```config
show bridge [GROUP] [INTERFACE]
```

### show bridge ip filter [INTERFACE]
- mode: `exec`
```config
show bridge ip filter [INTERFACE]
```

### show bridge ip filter dynamic [INTERFACE]
- mode: `exec`
```config
show bridge ip filter dynamic [INTERFACE]
```

### show bridge ip filter statistics [INTERFACE]
- mode: `exec`
```config
show bridge ip filter statistics [INTERFACE]
```

### show bridge ipv6 filter [INTERFACE]
- mode: `exec`
```config
show bridge ipv6 filter [INTERFACE]
```

### show bridge ipv6 filter dynamic [INTERFACE]
- mode: `exec`
```config
show bridge ipv6 filter dynamic [INTERFACE]
```

### show bridge ipv6 filter statistics [INTERFACE]
- mode: `exec`
```config
show bridge ipv6 filter statistics [INTERFACE]
```

### show bridge [GROUP] traffic [INTERFACE]
- mode: `exec`
```config
show bridge [GROUP] traffic [INTERFACE]
```

### clear bridge [GROUP] [INTERFACE]
- mode: `config`
```config
clear bridge [GROUP] [INTERFACE]
```

### clear bridge ip filter dynamic [INTERFACE]
- mode: `config`
```config
clear bridge ip filter dynamic [INTERFACE]
```

### clear bridge ip filter hit-count [INTERFACE]
- mode: `config`
```config
clear bridge ip filter hit-count [INTERFACE]
```

### clear bridge ip filter statistics [INTERFACE]
- mode: `config`
```config
clear bridge ip filter statistics [INTERFACE]
```

### clear bridge ipv6 filter dynamic [INTERFACE]
- mode: `config`
```config
clear bridge ipv6 filter dynamic [INTERFACE]
6-10
```

