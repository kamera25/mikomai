---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-nec_ix-crm_ver10_11_1_2-ipv6_acl
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: acl
category: configuration
command_type: configure
openconfig_paths:
- /acl
yang_modules:
- acl/openconfig-acl.yang
- acl/openconfig-icmpv4-types.yang
- acl/openconfig-icmpv6-types.yang
- acl/openconfig-packet-match-types.yang
- acl/openconfig-packet-match.yang
parent_index: openconfig/acl/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- acl
- nec_ix
- access-list
- filter
- permit
- deny
- firewall
- nec
- univerge
- access
- control
- lists
- ipv6アクセスリスト
- crm
- ver10
- ipv6
- cache
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# NEC UNIVERGE IX Access Control Lists (ACL) / IPv6アクセスリスト (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 16, 制約ルール数: 0
- 章: IPv6アクセスリスト

## コマンドテンプレート
### ipv6 access-list NAME [SEQUENCE]
- mode: `config`
```config
ipv6 access-list NAME [SEQUENCE]
{permit | deny} { PROTOCOL | ip }
{src SRC | src-domain DOMAIN}
{dest DEST | dest-domain DOMAIN}
```

### ipv6 access-list cache [CACHE-SIZE]
- mode: `config`
```config
ipv6 access-list cache [CACHE-SIZE]
no ipv6 access-list cache
```

### ipv6 access-list cache timeout TIMEOUT
- mode: `config`
```config
ipv6 access-list cache timeout TIMEOUT
no ipv6 access-list cache timeout
```

### cache
- mode: `config`
```config
cache
ipv6 access-list disregard-case dns negative-
```

### ipv6 access-list dynamic NAME
- mode: `config`
```config
ipv6 access-list dynamic NAME
PROTOCOL [PORT] src SRC dest DEST
ipv6 access-list dynamic NAME
access ACL [in ACL [out ACL]]
no ipv6 access-list dynamic NAME [ ... ]
```

### ipv6 access-list dynamic cache [CACHE-SIZE]
- mode: `config`
```config
ipv6 access-list dynamic cache [CACHE-SIZE]
no ipv6 access-list dynamic cache
```

### TIME
- mode: `config`
```config
TIME
ipv6 access-list dynamic timer TIMER-TYPE
no ipv6 access-list dynamic timer [TIMER-TYPE]
```

### ipv6 access-list NAME option nocache
- mode: `config`
```config
ipv6 access-list NAME option nocache
no ipv6 access-list NAME option nocache
```

### ipv6 access-list NAME option optimize
- mode: `config`
```config
ipv6 access-list NAME option optimize
no ipv6 access-list NAME option optimize
```

### ipv6 access-list NAME sequence-mode
- mode: `config`
```config
ipv6 access-list NAME sequence-mode
```

### show ipv6 access-list [NAME]
- mode: `exec`
```config
show ipv6 access-list [NAME]
```

### show ipv6 access-list cache
- mode: `exec`
```config
show ipv6 access-list cache
```

### show ipv6 access-list dynamic [NAME]
- mode: `exec`
```config
show ipv6 access-list dynamic [NAME]
```

### clear ipv6 access-list cache
- mode: `config`
```config
clear ipv6 access-list cache
```

### clear ipv6 access-list dynamic hit-count [NAME]
- mode: `config`
```config
clear ipv6 access-list dynamic hit-count [NAME]
```

### clear ipv6 access-list hit-count [NAME]
- mode: `config`
```config
clear ipv6 access-list hit-count [NAME]
```

