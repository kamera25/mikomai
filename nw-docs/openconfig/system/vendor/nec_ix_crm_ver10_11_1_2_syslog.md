---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-syslog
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
- syslog
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / ログ情報－syslog (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0
- 章: ログ情報－syslog

## コマンドテンプレート
### syslog facility FACILITY
- mode: `config`
```config
syslog facility FACILITY
no syslog facility [FACILITY]
```

### syslog id hostname
- mode: `config`
```config
syslog id hostname
no syslog id hostname
```

### syslog ip enable
- mode: `config`
```config
syslog ip enable
no syslog ip enable
```

### syslog [vrf VRFNAME] ip host IP-ADDRESS
- mode: `config`
```config
syslog [vrf VRFNAME] ip host IP-ADDRESS
```

### syslog [vrf VRFNAME] ip source IP-ADDRESS
- mode: `config`
```config
syslog [vrf VRFNAME] ip source IP-ADDRESS
no syslog [vrf VRFNAME] ip source [IP-
ADDRESS]
```

### syslog ipv6 enable
- mode: `config`
```config
syslog ipv6 enable
no syslog ipv6 enable
```

### syslog ipv6 host ADDRESS [port PORT]
- mode: `config`
```config
syslog ipv6 host ADDRESS [port PORT]
```

### syslog ipv6 source IP-ADDRESS
- mode: `config`
```config
syslog ipv6 source IP-ADDRESS
no syslog ipv6 source [IP-ADDRESS]
```

### syslog rate-limit SEVERITY
- mode: `config`
```config
syslog rate-limit SEVERITY
```

### syslog timestamp TIMESTAMP
- mode: `config`
```config
syslog timestamp TIMESTAMP
no syslog timestamp
```

### show syslog statistics
- mode: `exec`
```config
show syslog statistics
```

### clear syslog statistics
- mode: `config`
```config
clear syslog statistics
```

