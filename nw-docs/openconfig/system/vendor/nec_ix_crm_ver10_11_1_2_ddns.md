---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-ddns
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
- ダイナミックdns
- crm
- ver10
- ddns
- account
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / ダイナミックDNS (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 14, 制約ルール数: 0
- 章: ダイナミックDNS

## コマンドテンプレート
### ddns enable
- mode: `config`
```config
ddns enable
no ddns enable
```

### ddns profile PROFILE-NAME
- mode: `config`
```config
ddns profile PROFILE-NAME
no ddns profile PROFILE-NAME
```

### ddns update [PROFILE-NAME]
- mode: `config`
```config
ddns update [PROFILE-NAME]
```

### account ACCOUNT
- mode: `config`
```config
account ACCOUNT
no account
```

### notify-interface INTERFACE
- mode: `config-if`
```config
notify-interface INTERFACE
no notify-interface
```

### outgoing-interface { INTERFACE }
- mode: `config-if`
```config
outgoing-interface { INTERFACE }
```

### password { plain | secret } PASSWORD
- mode: `config`
```config
password { plain | secret } PASSWORD
no password
```

### query QUERY
- mode: `config`
```config
query QUERY
no query
```

### source-interface INTERFACE
- mode: `config-if`
```config
source-interface INTERFACE
no source-interface
```

### ssl-protocol SSL-PROTOCOL
- mode: `config`
```config
ssl-protocol SSL-PROTOCOL
no ssl-protocol
```

### transport { ip | ipv6 }
- mode: `config`
```config
transport { ip | ipv6 }
no transport
```

### update-interval HOUR
- mode: `config`
```config
update-interval HOUR
no update-interval
```

### url URL
- mode: `config`
```config
url URL
no url
```

### show ddns [PROFILE-NAME]
- mode: `exec`
```config
show ddns [PROFILE-NAME]
```

