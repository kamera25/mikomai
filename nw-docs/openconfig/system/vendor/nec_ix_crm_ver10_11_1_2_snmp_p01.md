---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-snmp_p01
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
- snmp-agent
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / SNMP [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: SNMP [1/2]

## コマンドテンプレート
### snmp-agent contact CONTACT
- mode: `config`
```config
snmp-agent contact CONTACT
no snmp-agent contact
```

### snmp-agent ip community COMMUNITY
- mode: `config`
```config
snmp-agent ip community COMMUNITY
```

### snmp-agent ip enable
- mode: `config`
```config
snmp-agent ip enable
no snmp-agent ip enable
```

### snmp-agent [ vrf VRFNAME ] ip host ADDRESS
- mode: `config`
```config
snmp-agent [ vrf VRFNAME ] ip host ADDRESS
COMMUNITY [compatibility] [version
VERSION]
no snmp-agent [ vrf VRFNAME ] ip host
ADDRESS COMMUNITY [compatibility]
```

### snmp-agent ip trap COMMUNITY
- mode: `config`
```config
snmp-agent ip trap COMMUNITY
```

### snmp-agent ip trap-port PORT
- mode: `config`
```config
snmp-agent ip trap-port PORT
no snmp-agent ip trap-port PORT
```

### snmp-agent [ vrf VRFNAME ] ip trap-source
- mode: `config`
```config
snmp-agent [ vrf VRFNAME ] ip trap-source
```

### snmp-agent ipv6 community COMMUNITY [view
- mode: `config`
```config
snmp-agent ipv6 community COMMUNITY [view
VIEW] [ACCESSLIST] [ACCESS-TYPE]
no snmp-agent ipv6 community COMMUNITY
```

### snmp-agent ipv6 enable
- mode: `config`
```config
snmp-agent ipv6 enable
no snmp-agent ipv6 enable
```

### snmp-agent ipv6 host ADDRESS COMMUNITY
- mode: `config`
```config
snmp-agent ipv6 host ADDRESS COMMUNITY
```

### snmp-agent ipv6 trap COMMUNITY
- mode: `config`
```config
snmp-agent ipv6 trap COMMUNITY
```

### snmp-agent ipv6 trap-port PORT
- mode: `config`
```config
snmp-agent ipv6 trap-port PORT
no snmp-agent ipv6 trap-port PORT
```

### snmp-agent ipv6 trap-source
- mode: `config`
```config
snmp-agent ipv6 trap-source
```

### snmp-agent location LOCATION
- mode: `config`
```config
snmp-agent location LOCATION
no snmp-agent location
```

### snmp-agent message-size MESSAGE-SIZE
- mode: `config`
```config
snmp-agent message-size MESSAGE-SIZE
no snmp-agent message-size [MESSAGE-SIZE]
```

### ifstack
- mode: `config`
```config
ifstack
no snmp-agent mib-2 conceal-unconfigured –
22-20
snmp-agent mib-2 conceal-unconfigured-ifstack
```

### snmp-agent mib-2 ifalias {null | description}
- mode: `config`
```config
snmp-agent mib-2 ifalias {null | description}
```

### snmp-agent mib-2 ifdescr IFDESCR
- mode: `config`
```config
snmp-agent mib-2 ifdescr IFDESCR
no snmp-agent mib-2 ifdescr [IFDESCR]
```

### snmp-agent mib-2 ifindex {device DEVICE-
- mode: `config-if`
```config
snmp-agent mib-2 ifindex {device DEVICE-
NAME | interface {INTERFACE-NAME | range
{Dialer | Tunnel} MIN-MAX} | lapd DEVICE-
NAME} NUMBER
no snmp-agent mib-2 ifindex [device DEVICE-
NAME | interface {INTERFACE-NAME | range
```

### snmp-agent mib-2 ifspeed IFSPEED
- mode: `config`
```config
snmp-agent mib-2 ifspeed IFSPEED
no snmp-agent mib-2 ifspeed [IFSPEED]
```

### snmp-agent mib-2 iftype {IFTYPE-NUMBER｜
- mode: `config`
```config
snmp-agent mib-2 iftype {IFTYPE-NUMBER｜
IFTYPE-STRING}
no snmp-agent mib-2 iftype [IFTYPE-NUMBER
｜IFTYPE-STRING]
```

### snmp-agent trap-timeout DELAY [TRAP-TYPE]
- mode: `config`
```config
snmp-agent trap-timeout DELAY [TRAP-TYPE]
no snmp-agent trap-timeout [DELAY] [TRAP-
TYPE]
```

### snmp-agent view VIEW OID
- mode: `config`
```config
snmp-agent view VIEW OID
no snmp-agent view VIEW OID
```

### snmpv3 engine-id ENGINE-ID
- mode: `config`
```config
snmpv3 engine-id ENGINE-ID
no snmpv3 engine-id
```

### snmpv3 group GROUPNAME SECURITY-LEVEL
- mode: `config`
```config
snmpv3 group GROUPNAME SECURITY-LEVEL
```

