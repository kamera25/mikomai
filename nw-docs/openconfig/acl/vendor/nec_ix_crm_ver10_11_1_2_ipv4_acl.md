---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-nec_ix-crm_ver10_11_1_2-ipv4_acl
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
- ipv4アクセスリスト
- crm
- ver10
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# NEC UNIVERGE IX Access Control Lists (ACL) / IPv4アクセスリスト (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 16, 制約ルール数: 0
- 章: IPv4アクセスリスト

## コマンドテンプレート
### ip access-list NAME [SEQUENCE]
- mode: `config`
```config
ip access-list NAME [SEQUENCE]
{permit | deny} { PROTOCOL | ip }
{src SRC | src-domain DOMAIN}
{dest DEST | dest-domain DOMAIN}
```

### ip access-list cache [CACHE-SIZE]
- mode: `config`
```config
ip access-list cache [CACHE-SIZE]
no ip access-list cache
```

### ip access-list cache timeout TIMEOUT
- mode: `config`
```config
ip access-list cache timeout TIMEOUT
no ip access-list cache timeout
```

### ip access-list disregard-case dns negative-cache
- mode: `config`
```config
ip access-list disregard-case dns negative-cache
```

### ip access-list dynamic NAME
- mode: `config`
```config
ip access-list dynamic NAME
PROTOCOL [PORT] src SRC dest DEST
ip access-list dynamic NAME
access ACL [in ACL [out ACL]]
no ip access-list dynamic NAME [ ... ]
```

### ip access-list dynamic cache [CACHE-SIZE]
- mode: `config`
```config
ip access-list dynamic cache [CACHE-SIZE]
no ip access-list dynamic cache
```

### ip access-list dynamic timer TIMER-TYPE TIME
- mode: `config`
```config
ip access-list dynamic timer TIMER-TYPE TIME
no ip access-list dynamic timer [TIMER-TYPE]
```

### ip access-list NAME option nocache
- mode: `config`
```config
ip access-list NAME option nocache
no ip access-list NAME option nocache
```

### ip access-list NAME option optimize
- mode: `config`
```config
ip access-list NAME option optimize
no ip access-list NAME option optimize
```

### ip access-list NAME sequence-mode
- mode: `config`
```config
ip access-list NAME sequence-mode
```

### show ip access-list [NAME]
- mode: `exec`
```config
show ip access-list [NAME]
```

### show ip access-list cache
- mode: `exec`
```config
show ip access-list cache
```

### show ip access-list dynamic [NAME]
- mode: `exec`
```config
show ip access-list dynamic [NAME]
```

### clear ip access-list cache
- mode: `config`
```config
clear ip access-list cache
```

### clear ip access-list dynamic hit-count [NAME]
- mode: `config`
```config
clear ip access-list dynamic hit-count [NAME]
```

### clear ip access-list hit-count [NAME]
- mode: `config`
```config
clear ip access-list hit-count [NAME]
24-9
```

