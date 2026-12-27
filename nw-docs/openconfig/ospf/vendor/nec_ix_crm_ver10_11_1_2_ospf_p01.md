---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-nec_ix-crm_ver10_11_1_2-ospf_p01
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: ospf
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/ospfv2
yang_modules:
- ospf/openconfig-ospf-area-interface.yang
- ospf/openconfig-ospf-area.yang
- ospf/openconfig-ospf-common.yang
- ospf/openconfig-ospf-global.yang
- ospf/openconfig-ospf-policy.yang
parent_index: openconfig/ospf/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- ospf
- nec_ix
- ospfv2
- ospfv3
- area
- router-id
- lsa
- nec
- univerge
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# NEC UNIVERGE IX OSPFv2 / OSPFv3 / OSPF [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: OSPF [1/2]

## コマンドテンプレート
### area AID
- mode: `config`
```config
area AID
no area AID
```

### area AID default-cost COST
- mode: `config`
```config
area AID default-cost COST
no area AID default-cost [COST]
```

### command_3
- mode: `config`
```config
area AID nssa [no-summary] [translate] [stability-
interval SEC] [default-metric METRIC] [default-
metric-type TYPE]
no area AID nssa [no-summary] [translate]
```

### area AID range A.B.C.D/<0-32> {advertise | not-
- mode: `config`
```config
area AID range A.B.C.D/<0-32> {advertise | not-
advertise}
no area AID range A.B.C.D/<0-32> [advertise |
not-advertise]
```

### area AID stub [no-summary]
- mode: `config`
```config
area AID stub [no-summary]
no area AID stub [no-summary]
```

### area AID virtual-link A.B.C.D
- mode: `config`
```config
area AID virtual-link A.B.C.D
```

### compatible rfc1583
- mode: `config`
```config
compatible rfc1583
no compatible rfc1583
```

### default-metric METRIC
- mode: `config`
```config
default-metric METRIC
no default-metric METRIC
```

### distance [external DISTANCE]
- mode: `config`
```config
distance [external DISTANCE]
```

### distribute-list prefix|route-map LISTNAME
- mode: `config`
```config
distribute-list prefix|route-map LISTNAME
no distribute-list [prefix|route-map LISTNAME]
```

### ip ospf authentication [message-digest | null]
- mode: `config`
```config
ip ospf authentication [message-digest | null]
no ip ospf authentication [message-digest | null]
```

### ip ospf authentication-key PASSWORD
- mode: `config`
```config
ip ospf authentication-key PASSWORD
no ip ospf authentication-key [PASSWORD]
```

### ip ospf cost COST
- mode: `config`
```config
ip ospf cost COST
no ip ospf cost [COST]
```

### ip ospf dead-interval DEAD
- mode: `config`
```config
ip ospf dead-interval DEAD
OSPF
no ip ospf dead-interval [DEAD]
```

### ip ospf hello-interval HELLO
- mode: `config`
```config
ip ospf hello-interval HELLO
no ip ospf hello-interval [HELLO]
```

### ip ospf message-digest-key KEY_ID
- mode: `config`
```config
ip ospf message-digest-key KEY_ID
PASSWORD
no ip ospf message-digest-key [KEY_ID
PASSWORD]
```

### ip ospf mtu-ignore
- mode: `config`
```config
ip ospf mtu-ignore
no ip ospf mtu-ignore
```

### ip ospf neighbor A.B.C.D [poll-interval
- mode: `config`
```config
ip ospf neighbor A.B.C.D [poll-interval
INTERVAL] [priority PRIORITY]
no ip ospf neighbor A.B.C.D [poll-interval
INTERVAL] [priority PRIORITY]
```

### ip ospf network {broadcast | default | non-
- mode: `config`
```config
ip ospf network {broadcast | default | non-
broadcast | point-to-point}
no ip ospf network [broadcast | default | non-
broadcast | point-to-point]
```

### ip ospf priority PRIORITY
- mode: `config`
```config
ip ospf priority PRIORITY
no ip ospf priority [PRIORITY]
```

### ip ospf retransmit-interval RETRANSMIT
- mode: `config`
```config
ip ospf retransmit-interval RETRANSMIT
no ip ospf retransmit-interval [RETRANSMIT]
OSPF
```

### ip ospf transmit-delay DELAY
- mode: `config`
```config
ip ospf transmit-delay DELAY
no ip ospf transmit-delay [DELAY]
```

### ip router ospf PID
- mode: `config-router`
```config
ip router ospf PID
no ip router ospf PID
```

### AID
- mode: `config`
```config
AID
AID
network {A.B.C.D/<0-32> | INTERFACE} area
no network {A.B.C.D/<0-32> | INTERFACE} area
```

### nssa-range A.B.C.D/<0-32> [not-advertise]
- mode: `config`
```config
nssa-range A.B.C.D/<0-32> [not-advertise]
```

