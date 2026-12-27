---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-proxy_dns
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
- プロキシdns
- crm
- ver10
- proxy-dns
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / プロキシDNS (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 18, 制約ルール数: 0
- 章: プロキシDNS

## コマンドテンプレート
### proxy-dns interface INTERFACE [[url-list URL-
- mode: `config-if`
```config
proxy-dns interface INTERFACE [[url-list URL-
LIST] [priority PRIORITY] | ignore]
no proxy-dns interface INTERFACE [[url-list
URL-LIST] [priority PRIORITY] | ignore]
```

### proxy-dns [vrf VRFNAME] server IPv4ADDRESS
- mode: `config`
```config
proxy-dns [vrf VRFNAME] server IPv4ADDRESS
```

### proxy-dns ip access-list ACCESSLIST-NAME
- mode: `config`
```config
proxy-dns ip access-list ACCESSLIST-NAME
no proxy-dns ip access-list
```

### proxy-dns ip enable
- mode: `config`
```config
proxy-dns ip enable
no proxy-dns ip enable
```

### proxy-dns ip max-sessions SESSIONS
- mode: `config`
```config
proxy-dns ip max-sessions SESSIONS
no proxy-dns ip max-sessions SESSIONS
```

### proxy-dns ip query-interval INTERVAL
- mode: `config`
```config
proxy-dns ip query-interval INTERVAL
no proxy-dns ip query-interval INTERVAL
```

### proxy-dns ip query-response TIME
- mode: `config`
```config
proxy-dns ip query-response TIME
no proxy-dns ip query-response TIME
```

### proxy-dns ip query-retries RETRY
- mode: `config`
```config
proxy-dns ip query-retries RETRY
no proxy-dns ip query-retries RETRY
```

### proxy-dns ip request {both | ipv4-only}
- mode: `config`
```config
proxy-dns ip request {both | ipv4-only}
no proxy-dns ip request
```

### proxy-dns ipv6 access-list ACCESSLIST-NAME
- mode: `config`
```config
proxy-dns ipv6 access-list ACCESSLIST-NAME
no proxy-dns ipv6 access-list
```

### proxy-dns ipv6 enable
- mode: `config`
```config
proxy-dns ipv6 enable
no proxy-dns ipv6 enable
```

### proxy-dns ipv6 max-sessions SESSIONS
- mode: `config`
```config
proxy-dns ipv6 max-sessions SESSIONS
no proxy-dns ipv6 max-sessions SESSIONS
```

### proxy-dns ipv6 query-interval INTERVAL
- mode: `config`
```config
proxy-dns ipv6 query-interval INTERVAL
no proxy-dns ipv6 query-interval INTERVAL
```

### proxy-dns ipv6 query-response TIME
- mode: `config`
```config
proxy-dns ipv6 query-response TIME
no proxy-dns ipv6 query-response TIME
```

### proxy-dns ipv6 query-retries RETRY
- mode: `config`
```config
proxy-dns ipv6 query-retries RETRY
no proxy-dns ipv6 query-retries RETRY
```

### proxy-dns ipv6 request {both | ipv6-only}
- mode: `config`
```config
proxy-dns ipv6 request {both | ipv6-only}
no proxy-dns ipv6 request
```

### show proxy-dns [ip | ipv6 | vrf VRFNAME]
- mode: `exec`
```config
show proxy-dns [ip | ipv6 | vrf VRFNAME]
```

### clear proxy-dns session
- mode: `config`
```config
clear proxy-dns session
```

