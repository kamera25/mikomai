---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-global_config_p02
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
- グローバルコンフィグ編
- crm
- ver10
- terminal
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / 2. グローバルコンフィグ編 [2/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 2. グローバルコンフィグ編 [2/3]

## コマンドテンプレート
### terminal timeout TIME
- mode: `config`
```config
terminal timeout TIME
no terminal timeout
```

### terminal timestamp datetime
- mode: `config`
```config
terminal timestamp datetime
no terminal timestamp
```

### terminal vacant-message
- mode: `config`
```config
terminal vacant-message
no terminal vacant-message
```

### terminal width WIDTH
- mode: `config`
```config
terminal width WIDTH
```

### timezone HOURS [MINUTES]
- mode: `config`
```config
timezone HOURS [MINUTES]
```

### username USER-NAME password
- mode: `config`
```config
username USER-NAME password
{plain [MODE] | hash} PASSWORD [LEVEL]
no username USER-NAME
```

### utilization DEVICE-NAME int INTERVAL
- mode: `config`
```config
utilization DEVICE-NAME int INTERVAL
no utilization DEVICE-NAME [int INTERVAL]
```

### write memory
- mode: `config`
```config
write memory
```

### show buffers [DEVICE-NAME]
- mode: `exec`
```config
show buffers [DEVICE-NAME]
```

### show clock
- mode: `exec`
```config
show clock
```

### show config
- mode: `exec`
```config
show config
```

### show copyright
- mode: `exec`
```config
show copyright
```

### show default-config
- mode: `exec`
```config
show default-config
```

### show environment [history]
- mode: `exec`
```config
show environment [history]
```

### show hardware
- mode: `exec`
```config
show hardware
```

### show idb [INTERFACE | device-linkage]
- mode: `exec`
```config
show idb [INTERFACE | device-linkage]
```

### show memory
- mode: `exec`
```config
show memory
```

### show processes
- mode: `exec`
```config
show processes
```

### show queue [DEVICE-NAME]
- mode: `exec`
```config
show queue [DEVICE-NAME]
```

### show running-config
- mode: `exec`
```config
show running-config
```

### show startup-config
- mode: `exec`
```config
show startup-config
```

### show terminal
- mode: `exec`
```config
show terminal
```

### show uptime
- mode: `exec`
```config
show uptime
```

### show utilization [DEVICE-NAME | history]
- mode: `exec`
```config
show utilization [DEVICE-NAME | history]
```

### show version
- mode: `exec`
```config
show version
```

