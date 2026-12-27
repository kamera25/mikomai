---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-ssh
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
- ssh
- crm
- ver10
- ssh-server
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / ssh (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 16, 制約ルール数: 0
- 章: ssh

## コマンドテンプレート
### ssh-server accounting {default | LIST-NAME}
- mode: `config`
```config
ssh-server accounting {default | LIST-NAME}
no ssh-server accounting
```

### ssh-server authentication {default | LIST-NAME}
- mode: `config`
```config
ssh-server authentication {default | LIST-NAME}
no ssh-server authentication
```

### ssh-server authorization {default | LIST-NAME}
- mode: `config`
```config
ssh-server authorization {default | LIST-NAME}
no ssh-server authorization
```

### ssh-server encryption compatibility
- mode: `config`
```config
ssh-server encryption compatibility
no ssh-server encryption compatibility
```

### ssh-server ignore-window-size
- mode: `config`
```config
ssh-server ignore-window-size
no ssh-server ignore-window-size
```

### ssh-server ip access-list ACCESSLIST-NAME
- mode: `config`
```config
ssh-server ip access-list ACCESSLIST-NAME
no ssh-server ip access-list
```

### ssh-server ip enable
- mode: `config`
```config
ssh-server ip enable
no ssh-server ip enable
```

### ssh-server ip port PORT
- mode: `config`
```config
ssh-server ip port PORT
no ssh-server ip port
```

### ssh-server ipv6 access-list ACCESSLIST-NAME
- mode: `config`
```config
ssh-server ipv6 access-list ACCESSLIST-NAME
no ssh-server ipv6 access-list
```

### ssh-server ipv6 enable
- mode: `config`
```config
ssh-server ipv6 enable
no ssh-server ipv6 enable
```

### ssh-server ipv6 port PORT
- mode: `config`
```config
ssh-server ipv6 port PORT
no ssh-server ipv6 port
```

### ssh-server key-exchange compatibility
- mode: `config`
```config
ssh-server key-exchange compatibility
no ssh-server key-exchange compatibility
```

### ssh-server mac compatibility
- mode: `config`
```config
ssh-server mac compatibility
no ssh-server mac compatibility
```

### show ssh-server host-key fingerprint
- mode: `exec`
```config
show ssh-server host-key fingerprint
ssh
```

### show ssh-server sessions
- mode: `exec`
```config
show ssh-server sessions
```

### clear ssh-server sessions
- mode: `config`
```config
clear ssh-server sessions
```

