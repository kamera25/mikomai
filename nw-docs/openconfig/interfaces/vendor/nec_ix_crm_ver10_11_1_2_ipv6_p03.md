---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ipv6_p03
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
- crm
- ver10
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / IPv6 [3/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 24, 制約ルール数: 0
- 章: IPv6 [3/3]

## コマンドテンプレート
### show ipv6 address [INTERFACE]
- mode: `exec`
```config
show ipv6 address [INTERFACE]
```

### show ipv6 cache [verbose]
- mode: `exec`
```config
show ipv6 cache [verbose]
```

### show ipv6 gateway
- mode: `exec`
```config
show ipv6 gateway
9-21
```

### show ipv6 interface [INTERFACE]
- mode: `exec`
```config
show ipv6 interface [INTERFACE]
```

### show ipv6 local policy
- mode: `exec`
```config
show ipv6 local policy
```

### show ipv6 neighbor-discovery [INTERFACE]
- mode: `exec`
```config
show ipv6 neighbor-discovery [INTERFACE]
```

### show ipv6 neighbors [INTERFACE]
- mode: `exec`
```config
show ipv6 neighbors [INTERFACE]
```

### show ipv6 pmtu
- mode: `exec`
```config
show ipv6 pmtu
```

### show ipv6 policy [INTERFACE]
- mode: `exec`
```config
show ipv6 policy [INTERFACE]
```

### show ipv6 prefix [INTERFACE]
- mode: `exec`
```config
show ipv6 prefix [INTERFACE]
```

### show ipv6 protocols
- mode: `exec`
```config
show ipv6 protocols
```

### show ipv6 route [TYPE] [PREFIX/PREFIXLEN]
- mode: `exec`
```config
show ipv6 route [TYPE] [PREFIX/PREFIXLEN]
```

### show ipv6 routers [INTERFACE]
- mode: `exec`
```config
show ipv6 routers [INTERFACE]
```

### show ipv6 static-routes
- mode: `exec`
```config
show ipv6 static-routes
```

### show ipv6 traffic [INTERFACE]
- mode: `exec`
```config
show ipv6 traffic [INTERFACE]
```

### show ipv6 ufs-cache [ verbose ] [ entries
- mode: `exec`
```config
show ipv6 ufs-cache [ verbose ] [ entries
ENTRIES ]
```

### clear ipv6 cache
- mode: `config`
```config
clear ipv6 cache
```

### clear ipv6 local policy
- mode: `config`
```config
clear ipv6 local policy
```

### clear ipv6 neighbors [INTERFACE]
- mode: `config`
```config
clear ipv6 neighbors [INTERFACE]
```

### clear ipv6 pmtu [cache | statistics]
- mode: `config`
```config
clear ipv6 pmtu [cache | statistics]
```

### clear ipv6 policy [INTERFACE]
- mode: `config`
```config
clear ipv6 policy [INTERFACE]
```

### clear ipv6 route [INTERFACE]
- mode: `config`
```config
clear ipv6 route [INTERFACE]
```

### clear ipv6 traffic [INTERFACE]
- mode: `config`
```config
clear ipv6 traffic [INTERFACE]
```

### clear ipv6 ufs-cache
- mode: `config`
```config
clear ipv6 ufs-cache
```

