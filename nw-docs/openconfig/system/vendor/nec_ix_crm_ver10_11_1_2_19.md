---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-19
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
- コマンドリスト編
- crm
- ver10
- command
- command-action
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / 19. コマンドリスト編 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 6, 制約ルール数: 0
- 章: 19. コマンドリスト編

## コマンドテンプレート
### command SEQUENCE COMMAND
- mode: `config`
```config
command SEQUENCE COMMAND
no command SEQUENCE
```

### command-action execute LIST
- mode: `config`
```config
command-action execute LIST
```

### command-action list LIST
- mode: `config`
```config
command-action list LIST
no command-action list LIST
```

### command-action start
- mode: `config`
```config
command-action start
```

### command-action stop [STOP-TIME]
- mode: `config`
```config
command-action stop [STOP-TIME]
```

### wait SECONDS
- mode: `config`
```config
wait SECONDS
```

