---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-telnet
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
- telnet
- crm
- ver10
- telnet-server
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / telnet (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 11, 制約ルール数: 0
- 章: telnet

## コマンドテンプレート
### telnet HOST [ port PORT ] [ source SOURCE-
- mode: `config`
```config
telnet HOST [ port PORT ] [ source SOURCE-
ADDRESS ] [ ttl TTL ] [ vrf VRFNAME ]
```

### telnet-server accounting {default|LIST-NAME}
- mode: `config`
```config
telnet-server accounting {default|LIST-NAME}
no telnet-server accounting
```

### telnet-server authentication {default|LIST-NAME}
- mode: `config`
```config
telnet-server authentication {default|LIST-NAME}
no telnet-server authentication
```

### telnet-server authorization {default|LIST-NAME}
- mode: `config`
```config
telnet-server authorization {default|LIST-NAME}
no telnet-server authorization
```

### telnet-server ignore-window-size
- mode: `config`
```config
telnet-server ignore-window-size
no telnet-server ignore-window-size
```

### telnet-server ip access-list ACCESSLIST-NAME
- mode: `config`
```config
telnet-server ip access-list ACCESSLIST-NAME
no telnet-server ip access-list ACCESSLIST-
NAME
```

### telnet-server ip enable
- mode: `config`
```config
telnet-server ip enable
no telnet-server ip enable
```

### telnet-server ip port PORT
- mode: `config`
```config
telnet-server ip port PORT
no telnet-server ip port PORT
```

### NAME
- mode: `config`
```config
NAME
NAME
telnet-server ipv6 access-list ACCESSLIST-
no telnet-server ipv6 access-list ACCESSLIST-
```

### telnet-server ipv6 enable
- mode: `config`
```config
telnet-server ipv6 enable
no telnet-server ipv6 enable
```

### telnet-server ipv6 port PORT
- mode: `config`
```config
telnet-server ipv6 port PORT
no telnet-server ipv6 port PORT
```

