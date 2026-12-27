---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-27_p01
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
- httpサーバ編
- crm
- ver10
- http-server
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / 27. HTTPサーバ編 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 27. HTTPサーバ編 [1/2]

## コマンドテンプレート
### http-server authentication-method { basic |
- mode: `config`
```config
http-server authentication-method { basic |
digest }
no http-server authentication-method
```

### http-server cert mycert name NAME
- mode: `config`
```config
http-server cert mycert name NAME
no http-server cert mycert
```

### http-server cross-site allow
- mode: `config`
```config
http-server cross-site allow
no http-server cross-site allow
```

### http-server cross-site ip access-list
- mode: `config`
```config
http-server cross-site ip access-list
ACCESSLIST-NAME
no http-server cross-site ip access-list
```

### http-server cross-site { password | secret-
- mode: `config`
```config
http-server cross-site { password | secret-
password } PASSWORD
no http-server cross-site { password | secret-
password }
```

### http-server guest-username USER-NAME
- mode: `config`
```config
http-server guest-username USER-NAME
{ password | secret-password } PASSWORD
no http-server guest-username
```

### http-server ignore connection-keep-alive
- mode: `config`
```config
http-server ignore connection-keep-alive
no http-server ignore connection-keep-alive
```

### http-server ip access-list ACCESSLIST-NAME
- mode: `config`
```config
http-server ip access-list ACCESSLIST-NAME
no http-server ip access-list
```

### http-server ip enable
- mode: `config`
```config
http-server ip enable
no http-server ip enable
```

### http-server ip https-port PORT
- mode: `config`
```config
http-server ip https-port PORT
no http-server ip https-port
```

### http-server ip port PORT
- mode: `config`
```config
http-server ip port PORT
no http-server ip port
```

### http-server ipv6 access-list ACCESSLIST-
- mode: `config`
```config
http-server ipv6 access-list ACCESSLIST-
27-5
NAME
no http-server ipv6 access-list
```

### http-server ipv6 enable
- mode: `config`
```config
http-server ipv6 enable
no http-server ipv6 enable
```

### http-server ipv6 https-port PORT
- mode: `config`
```config
http-server ipv6 https-port PORT
no http-server ipv6 https-port
http
```

### http-server ipv6 port PORT
- mode: `config`
```config
http-server ipv6 port PORT
no http-server ipv6 port
```

### http-server max-host HOST
- mode: `config`
```config
http-server max-host HOST
no http-server max-host
```

### http-server max-session SESSION
- mode: `config`
```config
http-server max-session SESSION
no http-server max-session
```

### http-server monitor-username USER-NAME
- mode: `config`
```config
http-server monitor-username USER-NAME
{ password | secret-password } PASSWORD
no http-server monitor-username
```

### http-server protocol { both | http | https }
- mode: `config`
```config
http-server protocol { both | http | https }
no http-server protocol
```

### http-server restart
- mode: `config`
```config
http-server restart
```

### http-server terminal timeout TIME
- mode: `config`
```config
http-server terminal timeout TIME
no http-server terminal timeout
```

### http-server upload-limit SIZE
- mode: `config`
```config
http-server upload-limit SIZE
no http-server upload-limit
```

### http-server username USER-NAME [ { password
- mode: `config`
```config
http-server username USER-NAME [ { password
| secret-password } PASSWORD ]
no http-server username
```

### o COMMAND [ PARAM1 ... ]
- mode: `config`
```config
o COMMAND [ PARAM1 ... ]
no o COMMAND [ PARAM1 ... ]
```

### web-console {system | custom} MODE
- mode: `config`
```config
web-console {system | custom} MODE
no web-console {system | custom} MODE
```

