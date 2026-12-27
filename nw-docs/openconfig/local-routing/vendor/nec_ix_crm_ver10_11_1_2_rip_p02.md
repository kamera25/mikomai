---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-nec_ix-crm_ver10_11_1_2-rip_p02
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
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/static-routes]
[ParentIndex: openconfig/local-routing/INDEX.md]

# NEC UNIVERGE IX Local & Static Routing / RIP [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Local & Static Routing (/network-instances/network-instance/protocols/protocol/static-routes)
- 抽出コマンドテンプレート数: 6, 制約ルール数: 0
- 章: RIP [2/2]

## コマンドテンプレート
### show ip rip interface [INTERFACE]
- mode: `exec`
```config
show ip rip interface [INTERFACE]
```

### show ip rip neighbor [INTERFACE]
- mode: `exec`
```config
show ip rip neighbor [INTERFACE]
```

### show ip rip peer-information [INTERFACE]
- mode: `exec`
```config
show ip rip peer-information [INTERFACE]
```

### show ip rip statistics
- mode: `exec`
```config
show ip rip statistics
10-11
```

### clear ip rip process
- mode: `config`
```config
clear ip rip process
```

### clear ip rip statistics
- mode: `config`
```config
clear ip rip statistics
RIP
```

