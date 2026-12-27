---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-aaa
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
- aaa
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / AAA (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 24, 制約ルール数: 0
- 章: AAA

## コマンドテンプレート
### aaa accounting dot1x {default|LIST_NAME}
- mode: `config`
```config
aaa accounting dot1x {default|LIST_NAME}
TRIGGER METHOD1
```

### aaa accounting exec {default | LIST_NAME}
- mode: `config`
```config
aaa accounting exec {default | LIST_NAME}
TRIGGER METHOD1 [METHOD2]
```

### aaa accounting mac-auth {default | LIST-NAME}
- mode: `config`
```config
aaa accounting mac-auth {default | LIST-NAME}
TRIGGER METHOD1 [METHOD2]
```

### aaa accounting max-records MAX-RECORDS
- mode: `config`
```config
aaa accounting max-records MAX-RECORDS
no aaa accounting max-records
```

### aaa accounting network {default | LIST_NAME}
- mode: `config`
```config
aaa accounting network {default | LIST_NAME}
TRIGGER METHOD1 [METHOD2]
```

### aaa accounting ngn default TRIGGER
- mode: `config`
```config
aaa accounting ngn default TRIGGER
METHOD1
no aaa accounting ngn default
```

### aaa accounting resource default TRIGGER
- mode: `config`
```config
aaa accounting resource default TRIGGER
METHOD1 [METHOD2] [METHOD3]
```

### aaa accounting send stop-record authentication-
- mode: `config`
```config
aaa accounting send stop-record authentication-
failure
no aaa accounting send stop-record
authentication-failure
```

### aaa accounting system default TRIGGER
- mode: `config`
```config
aaa accounting system default TRIGGER
METHOD1 [METHOD2] [METHOD3]
```

### aaa accounting system-delay DELAY-TIME
- mode: `config`
```config
aaa accounting system-delay DELAY-TIME
no aaa accounting system-delay
```

### aaa authentication dot1x {default|LIST_NAME}
- mode: `config`
```config
aaa authentication dot1x {default|LIST_NAME}
METHOD1 [METHOD2] [METHOD3]
```

### aaa authentication fail-action {continue|stop}
- mode: `config`
```config
aaa authentication fail-action {continue|stop}
no aaa authentication fail-action
```

### aaa authentication login {default | LIST_NAME}
- mode: `config`
```config
aaa authentication login {default | LIST_NAME}
METHOD1 [METHOD2] [METHOD3]
```

### aaa authentication mac-auth {default | LIST-
- mode: `config`
```config
aaa authentication mac-auth {default | LIST-
NAME} METHOD1 [METHOD2] [METHOD3]
```

### aaa authentication ngn default METHOD1
- mode: `config`
```config
aaa authentication ngn default METHOD1
no aaa authentication ngn default
```

### aaa authentication ppp {default | LIST_NAME}
- mode: `config`
```config
aaa authentication ppp {default | LIST_NAME}
METHOD1 [METHOD2] [METHOD3]
```

### aaa authorization exec {default | LIST_NAME}
- mode: `config`
```config
aaa authorization exec {default | LIST_NAME}
METHOD1 [METHOD2] [METHOD3]
```

### aaa authorization network {default | LIST_NAME}
- mode: `config`
```config
aaa authorization network {default | LIST_NAME}
METHOD1 [METHOD2] [METHOD3]
```

### aaa enable
- mode: `config`
```config
aaa enable
no aaa enable
```

### aaa group server SERVER GROUP-NAME
- mode: `config`
```config
aaa group server SERVER GROUP-NAME
{ip|ipv6} ADDRESS
no aaa group server SERVER GROUP-NAME
```

### show aaa accounting-records [START END |
- mode: `exec`
```config
show aaa accounting-records [START END |
latest [NUMBER]]
```

### show aaa statistics
- mode: `exec`
```config
show aaa statistics
```

### clear aaa accounting-records
- mode: `config`
```config
clear aaa accounting-records
```

### clear aaa statistics
- mode: `config`
```config
clear aaa statistics
```

