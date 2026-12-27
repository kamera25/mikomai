---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-udp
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
- tcp
- udp編
- crm
- ver10
- show
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / 15. TCP/UDP編 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 5, 制約ルール数: 0
- 章: 15. TCP/UDP編

## コマンドテンプレート
### tcp ack-challenge {rate-limit RATE | burst-count
- mode: `config`
```config
tcp ack-challenge {rate-limit RATE | burst-count
COUNT}
no tcp ack-challenge
```

### show tcp
- mode: `exec`
```config
show tcp
```

### show tcp tcb [detail]
- mode: `exec`
```config
show tcp tcb [detail]
```

### clear tcp traffic
- mode: `config`
```config
clear tcp traffic
```

### clear udp traffic
- mode: `config`
```config
clear udp traffic
```

