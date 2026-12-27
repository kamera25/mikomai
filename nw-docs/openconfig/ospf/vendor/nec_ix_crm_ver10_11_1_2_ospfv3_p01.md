---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-nec_ix-crm_ver10_11_1_2-ospfv3_p01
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

# NEC UNIVERGE IX OSPFv2 / OSPFv3 / OSPFv3 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: OSPFv3 [1/2]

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
no area AID default-cost COST
```

### area AID range PREFIX/PREFIXLEN
- mode: `config`
```config
area AID range PREFIX/PREFIXLEN
{advertise | not-advertise}
no area AID range PREFIX/PREFIXLEN
```

### area AID stub [no-summary]
- mode: `config`
```config
area AID stub [no-summary]
no area AID stub [no-summary]
```

### distance [external DISTANCE]
- mode: `config`
```config
distance [external DISTANCE]
```

### ipv6 ospf cost COST
- mode: `config`
```config
ipv6 ospf cost COST
no ipv6 ospf cost [COST]
```

### ipv6 ospf dead-interval DEAD
- mode: `config`
```config
ipv6 ospf dead-interval DEAD
no ipv6 ospf dead-interval [DEAD]
```

### ipv6 ospf hello-interval HELLO
- mode: `config`
```config
ipv6 ospf hello-interval HELLO
no ipv6 ospf hello-interval [HELLO]
```

### ipv6 ospf neighbor PROCESS-ID A.B.C.D
- mode: `config`
```config
ipv6 ospf neighbor PROCESS-ID A.B.C.D
NEIGHBOR-ADDRESS
```

### ipv6 ospf priority PRIORITY
- mode: `config`
```config
ipv6 ospf priority PRIORITY
no ipv6 ospf priority [PRIORITY]
```

### ipv6 ospf retransmit-interval RETRANSMIT
- mode: `config`
```config
ipv6 ospf retransmit-interval RETRANSMIT
no ipv6 ospf retransmit-interval [RETRANSMIT]
```

### ipv6 ospf transmit-delay DELAY
- mode: `config`
```config
ipv6 ospf transmit-delay DELAY
no ipv6 ospf transmit-delay [DELAY]
```

### ipv6 router ospf PID
- mode: `config-router`
```config
ipv6 router ospf PID
no ipv6 router ospf PID
```

### network INTERFACE area AID
- mode: `config-if`
```config
network INTERFACE area AID
no network INTERFACE area AID
```

### originate-default [metric METRIC]
- mode: `config`
```config
originate-default [metric METRIC]
```

### passive-interface INTERFACE
- mode: `config-if`
```config
passive-interface INTERFACE
no passive-interface INTERFACE
```

### redistribute PROTOCOL [PROCESS-ID]
- mode: `config`
```config
redistribute PROTOCOL [PROCESS-ID]
```

### router-id A.B.C.D
- mode: `config`
```config
router-id A.B.C.D
no router-id A.B.C.D
```

### timers [delay DELAY] [hold HOLD]
- mode: `config`
```config
timers [delay DELAY] [hold HOLD]
no timers [delay DELAY] [hold HOLD]
```

### show ipv6 ospf area
- mode: `exec`
```config
show ipv6 ospf area
```

### show ipv6 ospf border-routers [PID]
- mode: `exec`
```config
show ipv6 ospf border-routers [PID]
```

### show ipv6 ospf database
- mode: `exec`
```config
show ipv6 ospf database
```

### show ipv6 ospf interface [INTERFACE]
- mode: `exec`
```config
show ipv6 ospf interface [INTERFACE]
```

### show ipv6 ospf neighbor [A.B.C.D]
- mode: `exec`
```config
show ipv6 ospf neighbor [A.B.C.D]
```

### show ipv6 ospf process [PID]
- mode: `exec`
```config
show ipv6 ospf process [PID]
```

