---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-pppoe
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
- pppoe
- crm
- ver10
- list
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / PPPoE (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0
- 章: PPPoE

## コマンドテンプレート
### pppoe access-concentrator AC-NAME
- mode: `config`
```config
pppoe access-concentrator AC-NAME
no pppoe access-concentrator [AC-NAME]
```

### pppoe host-uniq-tag
- mode: `config`
```config
pppoe host-uniq-tag
no pppoe host-uniq-tag
```

### LIST
- mode: `config-if`
```config
LIST
pppoe l2tp interface INTERFACE url-list URL-
PPPoE
no pppoe l2tp interface INTERFACE url-list URL-
LIST
```

### pppoe server
- mode: `config`
```config
pppoe server
no pppoe server
```

### pppoe service-name SERVICE-NAME
- mode: `config`
```config
pppoe service-name SERVICE-NAME
no pppoe service-name [SERVICE-NAME]
```

### show pppoe server
- mode: `exec`
```config
show pppoe server
```

### show pppoe session [INTERFACE]
- mode: `exec`
```config
show pppoe session [INTERFACE]
```

### show pppoe statistics [INTERFACE]
- mode: `exec`
```config
show pppoe statistics [INTERFACE]
```

### show pppoe status [INTERFACE]
- mode: `exec`
```config
show pppoe status [INTERFACE]
```

### clear pppoe statistics [INTERFACE]
- mode: `config`
```config
clear pppoe statistics [INTERFACE]
```

