---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-dns_resolver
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
- dnsリゾルバ
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / DNSリゾルバ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 20, 制約ルール数: 0
- 章: DNSリゾルバ

## コマンドテンプレート
### dns cache address-database [only | not-
- mode: `config`
```config
dns cache address-database [only | not-
preferred]
no dns cache address-database
```

### dns cache enable
- mode: `config`
```config
dns cache enable
no dns cache enable
```

### dns cache lifetime TIME
- mode: `config`
```config
dns cache lifetime TIME
no dns cache lifetime [TIME]
```

### dns cache max-records MAX-RECORDS
- mode: `config`
```config
dns cache max-records MAX-RECORDS
no dns cache max-records [MAX-RECORDS]
```

### dns fqdn-database initial-interval INTERVAL
- mode: `config`
```config
dns fqdn-database initial-interval INTERVAL
no dns fqdn-database initial-interval
```

### dns fqdn-database resolver retry count COUNT
- mode: `config`
```config
dns fqdn-database resolver retry count COUNT
no dns fqdn-database resolver retry count
```

### dns fqdn-database resolver timeout TIMEOUT
- mode: `config`
```config
dns fqdn-database resolver timeout TIMEOUT
no dns fqdn-database resolver timeout
```

### dns fqdn-database roundrobin
- mode: `config`
```config
dns fqdn-database roundrobin
no dns fqdn-database roundrobin
```

### dns fqdn-database update-interval INTERVAL
- mode: `config`
```config
dns fqdn-database update-interval INTERVAL
no dns fqdn-database update-interval
```

### dns host DOMAIN-NAME {ip | ipv6} {IPv4-
- mode: `config-if`
```config
dns host DOMAIN-NAME {ip | ipv6} {IPv4-
ADDRESS | IPv6-ADDRESS | auto |
INTERFACE {record-a | record-aaaa}}
```

### dns interoperability support-ip6.int
- mode: `config`
```config
dns interoperability support-ip6.int
no dns interoperability support-ip6.int
```

### dns ncache lifetime TIME
- mode: `config`
```config
dns ncache lifetime TIME
no dns ncache lifetime [TIME]
```

### dns transport-priority {ip | ipv6}
- mode: `config`
```config
dns transport-priority {ip | ipv6}
no dns transport-priority
```

### dns transport-routing
- mode: `config`
```config
dns transport-routing
no dns transport-routing
```

### ip name-server [vrf VRFNAME] ADDRESS
- mode: `config`
```config
ip name-server [vrf VRFNAME] ADDRESS
```

### ip name-server dynamic fixed-interface
- mode: `config`
```config
ip name-server dynamic fixed-interface
no ip name-server dynamic fixed-interface
```

### ipv6 name-server ADDRESS
- mode: `config`
```config
ipv6 name-server ADDRESS
no ipv6 name-server ADDRESS
```

### show dns cache [address-database]
- mode: `exec`
```config
show dns cache [address-database]
```

### show dns fqdn-database
- mode: `exec`
```config
show dns fqdn-database
```

### clear dns cache [address-database]
- mode: `config`
```config
clear dns cache [address-database]
```

