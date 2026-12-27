---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ethernet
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
- ethernet
- crm
- ver10
- connector-type
- dot1q
- duplex
- ifspeed-change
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

# NEC UNIVERGE IX Interfaces & IP Addressing / Ethernet (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 16, 制約ルール数: 0
- 章: Ethernet

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### connector-type TYPE
- mode: `config`
```config
connector-type TYPE
no connector-type
```

### dot1q min-frame-size MIN-FRAME-SIZE
- mode: `config`
```config
dot1q min-frame-size MIN-FRAME-SIZE
no dot1q min-frame-size [MIN-FRAME-SIZE]
```

### duplex DUPLEX
- mode: `config`
```config
duplex DUPLEX
no duplex
```

### ifspeed-change
- mode: `config`
```config
ifspeed-change
no ifspeed-change
```

### mdi-mdix MDI
- mode: `config`
```config
mdi-mdix MDI
no mdi-mdix
```

### port PORT duplex DUPLEX
- mode: `config`
```config
port PORT duplex DUPLEX
no port PORT duplex
```

### port LAG-PORT link-aggregation LAG
- mode: `config`
```config
port LAG-PORT link-aggregation LAG
no port LAG-PORT link-aggregation
```

### port PORT mdi-mdix MDI
- mode: `config`
```config
port PORT mdi-mdix MDI
no port PORT mdi-mdix
```

### port MONITOR-PORT mirror-port MIRROR-
- mode: `config`
```config
port MONITOR-PORT mirror-port MIRROR-
PORT DIRECTION
no port MONITOR-PORT mirror-port [MIRROR-
PORT DIRECTION]
```

### port PORT qos default-priority PRIORITY
- mode: `config`
```config
port PORT qos default-priority PRIORITY
no port PORT qos default-priority [PRIORITY]
router-port qos default-priority PRIORITY
no router-port qos default-priority [PRIORITY]
```

### port PORT shutdown
- mode: `config`
```config
port PORT shutdown
no port PORT shutdown
```

### port PORT speed SPEED
- mode: `config`
```config
port PORT speed SPEED
no port PORT speed
```

### qos scheduler SCHEDULER
- mode: `config`
```config
qos scheduler SCHEDULER
no qos scheduler [SCHEDULER]
```

### shutdown
- mode: `config`
```config
shutdown
3-13
no shutdown
```

### speed SPEED
- mode: `config`
```config
speed SPEED
no speed
```

### vlan-group GROUP port PORT [PORT [ ... ]]
- mode: `config`
```config
vlan-group GROUP port PORT [PORT [ ... ]]
no vlan-group GROUP [port PORT [ PORT [ ... ]]]
```

