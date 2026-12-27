---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: multicast-nec_ix-crm_ver10_11_1_2-mld
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: multicast
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/pim
yang_modules:
- multicast/openconfig-igmp-types.yang
- multicast/openconfig-igmp.yang
- multicast/openconfig-pim-types.yang
- multicast/openconfig-pim.yang
parent_index: openconfig/multicast/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- multicast
- nec_ix
- pim
- igmp
- rendezvous-point
- マルチキャスト
- nec
- univerge
- mld
- crm
- ver10
- ipv6
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: multicast | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/pim]
[ParentIndex: openconfig/multicast/INDEX.md]

# NEC UNIVERGE IX Multicast (PIM / IGMP) / MLD (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Multicast (PIM / IGMP) (/network-instances/network-instance/protocols/protocol/pim)
- 抽出コマンドテンプレート数: 15, 制約ルール数: 0
- 章: MLD

## コマンドテンプレート
### ipv6 mld downstream
- mode: `config`
```config
ipv6 mld downstream
no ipv6 mld downstream
```

### ipv6 mld query-interval TIME
- mode: `config`
```config
ipv6 mld query-interval TIME
no ipv6 mld query-interval
```

### ipv6 mld query-max-response-delay TIME
- mode: `config`
```config
ipv6 mld query-max-response-delay TIME
no ipv6 mld query-max-response-delay
```

### ipv6 mld robustness ROBUSTNESS
- mode: `config`
```config
ipv6 mld robustness ROBUSTNESS
no ipv6 mld robustness [ROBUSTNESS]
11-19
```

### ipv6 mld upstream
- mode: `config`
```config
ipv6 mld upstream
no ipv6 mld upstream
```

### ipv6 mld version {1 | 2 [only]}
- mode: `config`
```config
ipv6 mld version {1 | 2 [only]}
no ipv6 mld version
```

### show ipv6 mld listeners [INTERFACE]
- mode: `exec`
```config
show ipv6 mld listeners [INTERFACE]
```

### show ipv6 mld proxy
- mode: `exec`
```config
show ipv6 mld proxy
```

### show ipv6 mld routers [INTERFACE]
- mode: `exec`
```config
show ipv6 mld routers [INTERFACE]
```

### show ipv6 mld statistics [INTERFACE]
- mode: `exec`
```config
show ipv6 mld statistics [INTERFACE]
```

### show ipv6 mld status [INTERFACE]
- mode: `exec`
```config
show ipv6 mld status [INTERFACE]
```

### show ipv6 multicast-listener-discovery
- mode: `exec`
```config
show ipv6 multicast-listener-discovery
```

### show ipv6 multicast-listeners [INTERFACE]
- mode: `exec`
```config
show ipv6 multicast-listeners [INTERFACE]
```

### show ipv6 multicast-routers [INTERFACE]
- mode: `exec`
```config
show ipv6 multicast-routers [INTERFACE]
```

### clear ipv6 mld statistics [INTERFACE]
- mode: `config`
```config
clear ipv6 mld statistics [INTERFACE]
```

