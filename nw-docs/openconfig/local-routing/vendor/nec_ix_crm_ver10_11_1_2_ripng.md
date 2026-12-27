---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-nec_ix-crm_ver10_11_1_2-ripng
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: local-routing
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/static-routes
yang_modules:
- local-routing/openconfig-local-routing-network-instance.yang
- local-routing/openconfig-local-routing.yang
parent_index: openconfig/local-routing/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- local-routing
- nec_ix
- static route
- ip route
- default route
- next-hop
- gateway
- aggregate
- nec
- univerge
- local
- static
- routing
- ripng
- crm
- ver10
- ipv6
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/static-routes]
[ParentIndex: openconfig/local-routing/INDEX.md]

# NEC UNIVERGE IX Local & Static Routing / RIPng (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Local & Static Routing (/network-instances/network-instance/protocols/protocol/static-routes)
- 抽出コマンドテンプレート数: 24, 制約ルール数: 0
- 章: RIPng

## コマンドテンプレート
### ipv6 rip distribute-list TARGET PREFIX-LIST
- mode: `config`
```config
ipv6 rip distribute-list TARGET PREFIX-LIST
DIRECTION
no ipv6 rip distribute-list TARGET PREFIX-LIST
DIRECTION
```

### ipv6 rip enable
- mode: `config`
```config
ipv6 rip enable
no ipv6 rip enable
```

### ipv6 rip metric-offset METRIC
- mode: `config`
```config
ipv6 rip metric-offset METRIC
no ipv6 rip metric-offset [METRIC]
```

### ipv6 rip neighbor ADDRESS
- mode: `config`
```config
ipv6 rip neighbor ADDRESS
no ipv6 rip neighbor ADDRESS
```

### ipv6 rip originate-default [NEXTHOP] [METRIC]
- mode: `config`
```config
ipv6 rip originate-default [NEXTHOP] [METRIC]
no ipv6 rip originate-default [NEXTHOP]
```

### ipv6 rip receive
- mode: `config`
```config
ipv6 rip receive
no ipv6 rip receive
```

### ipv6 rip receive-default
- mode: `config`
```config
ipv6 rip receive-default
10-16
no ipv6 rip receive-default
```

### ipv6 rip send [unicast [only]]
- mode: `config`
```config
ipv6 rip send [unicast [only]]
no ipv6 rip send [unicast [only]]
```

### ipv6 rip send-default [only]
- mode: `config`
```config
ipv6 rip send-default [only]
no ipv6 rip send-default [only]
```

### ipv6 rip split-type TYPE
- mode: `config`
```config
ipv6 rip split-type TYPE
no ipv6 rip split-type [TYPE]
```

### ipv6 rip summary-address ADDRESS/PREFIX-
- mode: `config`
```config
ipv6 rip summary-address ADDRESS/PREFIX-
LEN
no ipv6 rip summary-address
ADDRESS/PREFIX-LEN
```

### ipv6 router rip
- mode: `config-router`
```config
ipv6 router rip
no ipv6 router rip
```

### distance DISTANCE
- mode: `config`
```config
distance DISTANCE
no distance [DISTANCE]
```

### distribute-list prefix PREFIX-LIST DIRECTION
- mode: `config`
```config
distribute-list prefix PREFIX-LIST DIRECTION
no distribute-list prefix PREFIX-LIST DIRECTION
```

### originate-default [METRIC]
- mode: `config`
```config
originate-default [METRIC]
no originate-default [METRIC]
```

### redistribute PROTOCOL [PROCESS-ID]
- mode: `config`
```config
redistribute PROTOCOL [PROCESS-ID]
```

### show ipv6 rip
- mode: `exec`
```config
show ipv6 rip
```

### show ipv6 rip database [INTERFACE]
- mode: `exec`
```config
show ipv6 rip database [INTERFACE]
```

### show ipv6 rip interface [INTERFACE]
- mode: `exec`
```config
show ipv6 rip interface [INTERFACE]
10-20
```

### show ipv6 rip neighbor [INTERFACE]
- mode: `exec`
```config
show ipv6 rip neighbor [INTERFACE]
```

### show ipv6 rip peer-information [INTERFACE]
- mode: `exec`
```config
show ipv6 rip peer-information [INTERFACE]
```

### show ipv6 rip statistics
- mode: `exec`
```config
show ipv6 rip statistics
```

### clear ipv6 rip process
- mode: `config`
```config
clear ipv6 rip process
```

### clear ipv6 rip statistics
- mode: `config`
```config
clear ipv6 rip statistics
```

