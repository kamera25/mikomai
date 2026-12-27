---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-sntp
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: system
category: configuration
command_type: configure
openconfig_paths:
- /system
yang_modules:
- system/openconfig-aaa-radius.yang
- system/openconfig-aaa-tacacs.yang
- system/openconfig-aaa-types.yang
- system/openconfig-aaa.yang
- system/openconfig-alarm-types.yang
parent_index: openconfig/system/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- system
- nec_ix
- hostname
- domain-name
- dns
- ntp
- clock
- nec
- univerge
- configuration
- operations
- sntp編
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / 26. NTP/SNTP編 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 11, 制約ルール数: 0
- 章: 26. NTP/SNTP編

## コマンドテンプレート
### ntp interval POLL-INTERVAL
- mode: `config`
```config
ntp interval POLL-INTERVAL
no ntp interval [POLL-INTERVAL]
```

### ntp ip access-list ACCESSLIST
- mode: `config`
```config
ntp ip access-list ACCESSLIST
no ntp ip access-list ACCESSLIST
```

### ntp ip enable
- mode: `config`
```config
ntp ip enable
no ntp ip enable
```

### ntp ipv6 access-list ACCESSLIST
- mode: `config`
```config
ntp ipv6 access-list ACCESSLIST
no ntp ipv6 access-list ACCESSLIST
```

### ntp ipv6 enable
- mode: `config`
```config
ntp ipv6 enable
no ntp ipv6 enable
```

### ntp master [STRATUM]
- mode: `config`
```config
ntp master [STRATUM]
no ntp master [STRATUM]
```

### ntp retry RETRY-COUNTS
- mode: `config`
```config
ntp retry RETRY-COUNTS
no ntp retry RETRY-COUNTS
```

### ntp [vrf VRFNAME] server ADDRESS
- mode: `config`
```config
ntp [vrf VRFNAME] server ADDRESS
```

### ntp source INTERFACE
- mode: `config`
```config
ntp source INTERFACE
no ntp source INTERFACE
```

### show ntp
- mode: `exec`
```config
show ntp
```

### clear ntp
- mode: `config`
```config
clear ntp
```

