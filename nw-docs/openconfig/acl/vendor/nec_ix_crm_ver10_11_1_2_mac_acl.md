---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-nec_ix-crm_ver10_11_1_2-mac_acl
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
- macアクセスリスト
- crm
- ver10
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# NEC UNIVERGE IX Access Control Lists (ACL) / MACアクセスリスト (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 7, 制約ルール数: 0
- 章: MACアクセスリスト

## コマンドテンプレート
### access-list NAME [SEQUENCE] {permit | deny}
- mode: `config`
```config
access-list NAME [SEQUENCE] {permit | deny}
src SRC dest DEST [cfi CFI] [cos COS]
```

### access-list cache [CACHE-SIZE]
- mode: `config`
```config
access-list cache [CACHE-SIZE]
no access-list cache
```

### access-list NAME sequence-mode [INTERVAL]
- mode: `config`
```config
access-list NAME sequence-mode [INTERVAL]
no access-list NAME sequence-mode
```

### show access-list [ACCESS-LIST-NAME]
- mode: `exec`
```config
show access-list [ACCESS-LIST-NAME]
```

### show access-list cache
- mode: `exec`
```config
show access-list cache
```

### clear access-list cache
- mode: `config`
```config
clear access-list cache
24-24
```

### clear access-list hit-count [ACCESS-LIST-NAME]
- mode: `config`
```config
clear access-list hit-count [ACCESS-LIST-NAME]
```

