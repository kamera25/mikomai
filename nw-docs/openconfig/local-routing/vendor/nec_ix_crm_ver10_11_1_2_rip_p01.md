---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-nec_ix-crm_ver10_11_1_2-rip_p01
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
- rip
- crm
- ver10
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/static-routes]
[ParentIndex: openconfig/local-routing/INDEX.md]

# NEC UNIVERGE IX Local & Static Routing / RIP [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Local & Static Routing (/network-instances/network-instance/protocols/protocol/static-routes)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: RIP [1/2]

## コマンドテンプレート
### ip rip authentication text KEY
- mode: `config`
```config
ip rip authentication text KEY
no ip rip authentication text [KEY]
```

### ip rip distribute-list TARGET PREFIX-LIST
- mode: `config`
```config
ip rip distribute-list TARGET PREFIX-LIST
```

### ip rip enable
- mode: `config`
```config
ip rip enable
no ip rip enable
```

### ip rip metric-offset METRIC
- mode: `config`
```config
ip rip metric-offset METRIC
no ip rip metric-offset [METRIC]
```

### ip rip neighbor ADDRESS
- mode: `config`
```config
ip rip neighbor ADDRESS
no ip rip neighbor ADDRESS
```

### ip rip originate-default [NEXTHOP] [METRIC]
- mode: `config`
```config
ip rip originate-default [NEXTHOP] [METRIC]
no ip rip originate-default [NEXTHOP] [METRIC]
```

### ip rip receive
- mode: `config`
```config
ip rip receive
no ip rip receive
```

### ip rip receive version VERSION
- mode: `config`
```config
ip rip receive version VERSION
no ip rip receive version [VERSION]
```

### ip rip receive-default
- mode: `config`
```config
ip rip receive-default
RIP
no ip rip receive-default
```

### ip rip send
- mode: `config`
```config
ip rip send
no ip rip send
```

### ip rip send unicast [only]
- mode: `config`
```config
ip rip send unicast [only]
no ip rip send unicast [only]
```

### ip rip send version VERSION
- mode: `config`
```config
ip rip send version VERSION
no ip rip send version [VERSION]
```

### ip rip send-default [only]
- mode: `config`
```config
ip rip send-default [only]
no ip rip send-default [only]
```

### ip rip split-type TYPE
- mode: `config`
```config
ip rip split-type TYPE
no ip rip split-type [TYPE]
```

### ip rip summary-address ADDRESS/MASKLEN
- mode: `config`
```config
ip rip summary-address ADDRESS/MASKLEN
```

### ip router rip
- mode: `config-router`
```config
ip router rip
no ip router rip
```

### auto-summary
- mode: `config`
```config
auto-summary
no auto-summary
10-7
```

### default-metric METRIC
- mode: `config`
```config
default-metric METRIC
no default-metric [METRIC]
```

### distance DISTANCE
- mode: `config`
```config
distance DISTANCE
no distance [DISTANCE]
```

### distribute-list prefix PREFIX-LIST [DIRECTION]
- mode: `config`
```config
distribute-list prefix PREFIX-LIST [DIRECTION]
no distribute-list prefix PREFIX-LIST
```

### originate-default [METRIC]
- mode: `config`
```config
originate-default [METRIC]
no originate-default [METRIC]
```

### redistribute PROTOCOL [PROCESS-ID | AS-
- mode: `config`
```config
redistribute PROTOCOL [PROCESS-ID | AS-
NUMBER] [metric METRIC] [tag TAG] [route-
map ROUTE-MAP]
no redistribute PROTOCOL [PROCESS-ID | AS-
NUMBER] [metric METRIC] [tag TAG] [route-
map ROUTE-MAP]
```

### timers UPDATE EXPIRE GARBAGE
- mode: `config`
```config
timers UPDATE EXPIRE GARBAGE
no timers [UPDATE] [EXPIRE] [GARBAGE]
```

### show ip rip
- mode: `exec`
```config
show ip rip
```

### show ip rip database [INTERFACE]
- mode: `exec`
```config
show ip rip database [INTERFACE]
```

