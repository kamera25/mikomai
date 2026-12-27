---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-global_config_p01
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
- banner
- password
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / 2. グローバルコンフィグ編 [1/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 2. グローバルコンフィグ編 [1/3]

## コマンドテンプレート
### banner {exec | login | motd}
- mode: `config`
```config
banner {exec | login | motd}
no banner {exec | login | motd}
```

### clock HOUR MINUTE SECONDS
- mode: `config`
```config
clock HOUR MINUTE SECONDS
```

### hostname HOSTNAME
- mode: `config`
```config
hostname HOSTNAME
no hostname
```

### password OLD-PASSWORD NEW-PASSWORD
- mode: `config`
```config
password OLD-PASSWORD NEW-PASSWORD
```

### poller rotor-preference [PREFERENCE]
- mode: `config`
```config
poller rotor-preference [PREFERENCE]
no poller rotor-preference
```

### service password-encryption
- mode: `config`
```config
service password-encryption
no service password-encryption
```

### service snmp-vrf
- mode: `config`
```config
service snmp-vrf
no service snmp-vrf
```

### service ssl-protocol SSL-PROTOCOL
- mode: `config`
```config
service ssl-protocol SSL-PROTOCOL
no service ssl-protocol
```

### system input-priority-queue high { cos mask
- mode: `config`
```config
system input-priority-queue high { cos mask
COS-MASK | tos mask TOS-MASK }
no system input-priority-queue high { cos mask |
tos mask }
```

### system information {wan | lan} SEQUENCE
- mode: `config`
```config
system information {wan | lan} SEQUENCE
INTERFACE
no system information {wan | lan} SEQUENCE
```

### system interfaces {bvi BVI-INTERFACES
- mode: `config`
```config
system interfaces {bvi BVI-INTERFACES
| tunnel TUNNEL-INTERFACES
| loopback LOOPBACK-INTERFACES
| null NULL-INTERFACES}
no system interfaces {bvi | tunnel | loopback
| null}
```

### system latency-control disabled
- mode: `config`
```config
system latency-control disabled
no system latency-control disabled
```

### system post suppress-alarm ALARM
- mode: `config`
```config
system post suppress-alarm ALARM
no system post suppress-alarm ALARM
```

### system qos max-classes MAX-CLASSES
- mode: `config`
```config
system qos max-classes MAX-CLASSES
```

### system subinterfaces DEVICE-NAME MAX-
- mode: `config`
```config
system subinterfaces DEVICE-NAME MAX-
SUBINTERFACES
no system subinterfaces DEVICE-NAME
```

### system swhub-shaping disabled
- mode: `config`
```config
system swhub-shaping disabled
no system swhub-shaping disabled
```

### terminal accounting {default | LIST-NAME}
- mode: `config`
```config
terminal accounting {default | LIST-NAME}
no terminal accounting
```

### terminal authentication {default | LIST-NAME}
- mode: `config`
```config
terminal authentication {default | LIST-NAME}
no terminal authentication
```

### terminal authorization {default | LIST-NAME}
- mode: `config`
```config
terminal authorization {default | LIST-NAME}
no terminal authorization
```

### terminal default-length LENGTH
- mode: `config`
```config
terminal default-length LENGTH
no terminal default-length
```

### terminal default-width WIDTH
- mode: `config`
```config
terminal default-width WIDTH
no terminal default-width
```

### terminal length LENGTH
- mode: `config`
```config
terminal length LENGTH
```

### terminal speed BAUDRATE
- mode: `config`
```config
terminal speed BAUDRATE
```

### terminal suppress-emanon
- mode: `config`
```config
terminal suppress-emanon
no terminal suppress-emanon
```

### terminal suppress-highlight
- mode: `config`
```config
terminal suppress-highlight
no terminal suppress-highlight
```

