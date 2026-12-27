---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-interface
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: interfaces
category: configuration
command_type: configure
openconfig_paths:
- /interfaces/interface
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- interfaces
- nec_ix
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- nec
- univerge
- addressing
- インタフェース
- crm
- ver10
- auto-connect
- bandwidth
- connect
- description
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / インタフェース (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 18, 制約ルール数: 0
- 章: インタフェース

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### auto-connect
- mode: `config`
```config
auto-connect
no auto-connect
```

### bandwidth BANDWIDTH
- mode: `config`
```config
bandwidth BANDWIDTH
no bandwidth
```

### connect [INTERFACE-NAME]
- mode: `config`
```config
connect [INTERFACE-NAME]
```

### description DESCRIPTION
- mode: `config`
```config
description DESCRIPTION
no description
```

### device DEVICE-NAME
- mode: `config`
```config
device DEVICE-NAME
```

### encapsulation ppp
- mode: `config`
```config
encapsulation ppp
encapsulation pppoe
encapsulation dot1q TAG-ID [tpid TPID]
no encapsulation dot1q
```

### forced-disconnect-time TIME
- mode: `config`
```config
forced-disconnect-time TIME
no forced-disconnect-time
```

### idle-time IDLE-TIME [DIRECTION]
- mode: `config`
```config
idle-time IDLE-TIME [DIRECTION]
no idle-time
```

### interface INTERFACE-NAME
- mode: `config-if`
```config
interface INTERFACE-NAME
no interface INTERFACE-NAME
```

### interface range Tunnel MIN-MAX
- mode: `config-if`
```config
interface range Tunnel MIN-MAX
interface range DEVICE-NAME sub MIN-MAX
no interface range Tunnel MIN-MAX
no interface range DEVICE-NAME sub MIN-MAX
```

### keepalive TIME COUNT
- mode: `config`
```config
keepalive TIME COUNT
no keepalive
```

### reset [INTERFACE-NAME]
- mode: `config`
```config
reset [INTERFACE-NAME]
```

### reset [DEVICE-NAME]
- mode: `config`
```config
reset [DEVICE-NAME]
```

### shutdown
- mode: `config`
```config
shutdown
no shutdown
```

### show devices [DEVICE-NAME] [detail]
- mode: `exec`
```config
show devices [DEVICE-NAME] [detail]
```

### show interfaces [INTERFACE-NAME]
- mode: `exec`
```config
show interfaces [INTERFACE-NAME]
```

### show vlans [VLAN-ID]
- mode: `exec`
```config
show vlans [VLAN-ID]
```

### clear interface [INTERFACE-NAME]
- mode: `config-if`
```config
clear interface [INTERFACE-NAME]
```

