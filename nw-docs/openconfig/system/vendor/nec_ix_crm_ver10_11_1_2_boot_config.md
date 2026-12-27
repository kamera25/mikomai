---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-boot_config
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
- ブートコンフィグ
- crm
- ver10
- boot
- copy
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / ブートコンフィグ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 7, 制約ルール数: 0
- 章: ブートコンフィグ

## コマンドテンプレート
### boot connector-type TYPE
- mode: `config`
```config
boot connector-type TYPE
no boot connector-type
```

### boot entry { flash [PROGRAM]
- mode: `config`
```config
boot entry { flash [PROGRAM]
| REMOTE-HOST PROGRAM
```

### boot source-address INTERFACE
- mode: `config`
```config
boot source-address INTERFACE
ADDRESS/MASK-LEN
no boot source-address INTERFACE
ADDRESS/MASK-LEN
```

### copy running-config
- mode: `config`
```config
copy running-config
{ default-config | startup-config }
copy FILENAME FILENAME
copy FILENAME REMOTE-HOST:FILENAME
```

### erase { [flash] FILENAME
- mode: `config`
```config
erase { [flash] FILENAME
| startup-config | default-config }
erase usbmemX[.Y]:PATH/USBFILENAME
```

### tftp get REMOTE-HOST:FILENAME FILENAME
- mode: `config`
```config
tftp get REMOTE-HOST:FILENAME FILENAME
```

### show flash [FILENAME [md5]]
- mode: `exec`
```config
show flash [FILENAME [md5]]
```

