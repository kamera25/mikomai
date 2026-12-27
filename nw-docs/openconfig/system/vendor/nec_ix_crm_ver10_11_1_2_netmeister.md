---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-netmeister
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
- netmeister
- crm
- ver10
- nm
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / NetMeister (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 21, 制約ルール数: 0
- 章: NetMeister

## コマンドテンプレート
### nm alarm notify TYPE SEVERITY
- mode: `config`
```config
nm alarm notify TYPE SEVERITY
no nm alarm notify TYPE
```

### nm account GROUPID password { plain | secret }
- mode: `config`
```config
nm account GROUPID password { plain | secret }
PASSWORD
no nm account
```

### nm ddns hostname HOSTNAME
- mode: `config`
```config
nm ddns hostname HOSTNAME
no nm ddns hostname
```

### nm ddns notify [seq SEQNUM] interface
- mode: `config-if`
```config
nm ddns notify [seq SEQNUM] interface
INTERFACE [protocol { ip | ipv6 | both }]
no nm ddns notify
```

### nm [vrf VRFNAME] { ip | ipv6 } enable [ ngn-
- mode: `config`
```config
nm [vrf VRFNAME] { ip | ipv6 } enable [ ngn-
private { auto | east | west } [ mqtt force ] ]
no nm [vrf VRFNAME] { ip | ipv6 } enable
```

### nm logging enable [level SEVERITY]
- mode: `config`
```config
nm logging enable [level SEVERITY]
no nm logging enable
```

### nm management ip ADDRESS
- mode: `config`
```config
nm management ip ADDRESS
no nm management ip
NetMeister
```

### nm mqtt port PORT
- mode: `config`
```config
nm mqtt port PORT
no nm mqtt
```

### nm outgoing-interface INTERFACE [IPv4-
- mode: `config-if`
```config
nm outgoing-interface INTERFACE [IPv4-
NEXTHOP | IPv6-NEXTHOP | auto] [protocol
{ ip | ipv6 }]
no nm outgoing-interface
```

### nm provisioning { enable [no-saveconfig] |
- mode: `config`
```config
nm provisioning { enable [no-saveconfig] |
disable }
no nm provisioning [enable | disable]
```

### nm proxy URL
- mode: `config`
```config
nm proxy URL
no nm proxy URL
```

### nm sitename SITEID
- mode: `config`
```config
nm sitename SITEID
no nm sitename
```

### nm source-address {SOURCE-ADDRESS |
- mode: `config`
```config
nm source-address {SOURCE-ADDRESS |
INTERFACE} [protocol { ip | ipv6 }]
no nm source-address
```

### nm standby ddns notify interface INTERFACE
- mode: `config-if`
```config
nm standby ddns notify interface INTERFACE
```

### nm standby { ip | ipv6 } enable [ ngn-private
- mode: `config`
```config
nm standby { ip | ipv6 } enable [ ngn-private
NetMeister
{ auto | east | west } [ mqtt force ] ]
no nm standby { ip | ipv6 } enable
```

### nm standby outgoing-interface INTERFACE
- mode: `config-if`
```config
nm standby outgoing-interface INTERFACE
```

### nm standby source-address {SOURCE-
- mode: `config`
```config
nm standby source-address {SOURCE-
ADDRESS | INTERFACE} [protocol { ip |
ipv6 }]
no nm standby source-address
```

### nm update
- mode: `config`
```config
nm update
```

### show nm information [detail]
- mode: `exec`
```config
show nm information [detail]
```

### show nm statistics
- mode: `exec`
```config
show nm statistics
```

### clear nm statistics
- mode: `config`
```config
clear nm statistics
```

