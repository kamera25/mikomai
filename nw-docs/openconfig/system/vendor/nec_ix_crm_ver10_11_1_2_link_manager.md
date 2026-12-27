---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-link_manager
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
- リンクマネージャ
- crm
- ver10
- connect-timeout
- default-action
- group-main
- group-sub
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / リンクマネージャ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 14, 制約ルール数: 0
- 章: リンクマネージャ

## コマンドテンプレート
### connect-timeout TIME
- mode: `config`
```config
connect-timeout TIME
no connect-timeout
```

### default-action {deny | permit} [ignore-auth]
- mode: `config`
```config
default-action {deny | permit} [ignore-auth]
no default-action
```

### group-main MAIN {base64 | ascii} NAME
- mode: `config`
```config
group-main MAIN {base64 | ascii} NAME
no group-main MAIN
```

### group-sub SUB {base64 | ascii} NAME
- mode: `config`
```config
group-sub SUB {base64 | ascii} NAME
no group-sub SUB
```

### import guest
- mode: `config`
```config
import guest
```

### linkmgr enable
- mode: `config`
```config
linkmgr enable
no linkmgr enable
```

### linkmgr profile
- mode: `config`
```config
linkmgr profile
no linkmgr profile
```

### SUB]
- mode: `config`
```config
SUB]
SUB]
linkmgr terminal group-main MAIN [group-sub
no linkmgr terminal group-main MAIN [group-sub
```

### refresh-interval INTERVAL
- mode: `config`
```config
refresh-interval INTERVAL
no refresh-interval
```

### terminal MACADDR {deny | permit} [ignore-auth]
- mode: `config`
```config
terminal MACADDR {deny | permit} [ignore-auth]
```

### show linkmgr terminal [MACADDR | guest |
- mode: `exec`
```config
show linkmgr terminal [MACADDR | guest |
group-main MAIN]
```

### clear linkmgr refresh-interval [MACADDR | guest
- mode: `config`
```config
clear linkmgr refresh-interval [MACADDR | guest
| group-main MAIN]
```

### clear linkmgr statistics [MACADDR | guest |
- mode: `config`
```config
clear linkmgr statistics [MACADDR | guest |
group-main MAIN]
```

### clear linkmgr terminal {MACADDR | guest}
- mode: `config`
```config
clear linkmgr terminal {MACADDR | guest}
```

