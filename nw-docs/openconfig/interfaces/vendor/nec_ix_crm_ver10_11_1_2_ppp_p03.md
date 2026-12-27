---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ppp_p03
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
- ppp
- crm
- ver10
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / PPP [3/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 19, 制約ルール数: 0
- 章: PPP [3/3]

## コマンドテンプレート
### show ppp chap
- mode: `exec`
```config
show ppp chap
```

### show ppp control authentication
- mode: `exec`
```config
show ppp control authentication
```

### show ppp control connection
- mode: `exec`
```config
show ppp control connection
```

### show ppp control ipcp
- mode: `exec`
```config
show ppp control ipcp
```

### show ppp control ipv6cp
- mode: `exec`
```config
show ppp control ipv6cp
```

### show ppp control lcp
- mode: `exec`
```config
show ppp control lcp
```

### show ppp control multilink
- mode: `exec`
```config
show ppp control multilink
```

### show ppp errors
- mode: `exec`
```config
show ppp errors
```

### show ppp ipcp
- mode: `exec`
```config
show ppp ipcp
```

### show ppp ip
- mode: `exec`
```config
show ppp ip
```

### show ppp ipv6
- mode: `exec`
```config
show ppp ipv6
```

### show ppp ipv6cp
- mode: `exec`
```config
show ppp ipv6cp
```

### show ppp lcp
- mode: `exec`
```config
show ppp lcp
```

### show ppp multilink
- mode: `exec`
```config
show ppp multilink
```

### show ppp pap
- mode: `exec`
```config
show ppp pap
```

### show ppp password
- mode: `exec`
```config
show ppp password
```

### show ppp profile [PROFILE-NAME]
- mode: `exec`
```config
show ppp profile [PROFILE-NAME]
```

### show ppp provide-ip-address
- mode: `exec`
```config
show ppp provide-ip-address
```

### clear ppp statistics
- mode: `config`
```config
clear ppp statistics
```

