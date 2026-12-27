---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-snmp_p02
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
- snmp
- crm
- ver10
- snmpv3
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / SNMP [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0
- 章: SNMP [2/2]

## コマンドテンプレート
### snmpv3 [ vrf VRFNAME ] ip host ADDRESS
- mode: `config`
```config
snmpv3 [ vrf VRFNAME ] ip host ADDRESS
USERNAME
no snmpv3 [ vrf VRFNAME ] ip host ADDRESS
USERNAME
```

### snmpv3 ipv6 host ADDRESS USERNAME
- mode: `config`
```config
snmpv3 ipv6 host ADDRESS USERNAME
no snmpv3 ipv6 host ADDRESS USERNAME
```

### snmpv3 engineboots {sync | ENGINEBOOTS}
- mode: `config`
```config
snmpv3 engineboots {sync | ENGINEBOOTS}
no snmpv3 engineboots
```

### snmpv3 no-password enable
- mode: `config`
```config
snmpv3 no-password enable
no snmpv3 no-password enable
```

### snmpv3 trap USERNAME [GROUP [TRAP] | link-
- mode: `config`
```config
snmpv3 trap USERNAME [GROUP [TRAP] | link-
status]
no snmpv3 trap USERNAME [GROUP [TRAP] |
link-status]
```

### snmpv3 user USERNAME GROUPNAME [auth
- mode: `config`
```config
snmpv3 user USERNAME GROUPNAME [auth
AUTH-PROTOCOL {plain | secret} AUTH-
PASS [priv PRIV-PROTOCOL [{plain | secret}
PRIV-PASS]]]
no snmpv3 user USERNAME
```

### show snmp-agent community [{ip | ipv6}
- mode: `exec`
```config
show snmp-agent community [{ip | ipv6}
```

### show snmp-agent statistics
- mode: `exec`
```config
show snmp-agent statistics
```

### clear snmp-agent statistics
- mode: `config`
```config
clear snmp-agent statistics
```

### show snmpv3 user [USERNAME]
- mode: `exec`
```config
show snmpv3 user [USERNAME]
```

