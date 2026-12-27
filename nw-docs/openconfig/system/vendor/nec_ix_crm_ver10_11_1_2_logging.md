---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-logging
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
- ログ情報
- ロギング
- crm
- ver10
- event-terminal
- logging
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / ログ情報－ロギング (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0
- 章: ログ情報－ロギング

## コマンドテンプレート
### event-terminal [start | stop]
- mode: `config`
```config
event-terminal [start | stop]
```

### logging buffered [BUFFER-SIZE]
- mode: `config`
```config
logging buffered [BUFFER-SIZE]
```

### logging event-delay EVENT DELAY
- mode: `config`
```config
logging event-delay EVENT DELAY
no logging event-delay [EVENT]
```

### logging packet DEVICE-NAME
- mode: `config`
```config
logging packet DEVICE-NAME
```

### logging subsystem SUBSYSTEM SEVERITY
- mode: `config`
```config
logging subsystem SUBSYSTEM SEVERITY
logging subsystem SUBSYSTEM {include |
exclude} NUMBER...
no logging subsystem SUBSYSTEM [SEVERITY
| include | exclude]
```

### logging timestamp {timeofday | uptime |
- mode: `config`
```config
logging timestamp {timeofday | uptime |
datetime}
no logging timestamp [timeofday | uptime |
datetime]
```

### show logging [START END | last LAST]
- mode: `exec`
```config
show logging [START END | last LAST]
```

### show logging output
- mode: `exec`
```config
show logging output
usbmemX[.Y]:PATH/FILENAME
```

### show logging statistics [SUBSYSTEM]
- mode: `exec`
```config
show logging statistics [SUBSYSTEM]
```

### clear event
- mode: `config`
```config
clear event
```

### clear logging
- mode: `config`
```config
clear logging
```

### clear logging statistics [SUBSYSTEM]
- mode: `config`
```config
clear logging statistics [SUBSYSTEM]
```

