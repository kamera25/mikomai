---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-nec_ix-crm_ver10_11_1_2-url_filter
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
- urlフィルタ
- crm
- ver10
- ignore
- url-filter
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# NEC UNIVERGE IX Access Control Lists (ACL) / URLフィルタ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 19, 制約ルール数: 0
- 章: URLフィルタ

## コマンドテンプレート
### ignore file-extension [EXTENSIONS]
- mode: `config`
```config
ignore file-extension [EXTENSIONS]
no ignore file-extension
```

### url-filter URL-LIST SEQ DIRECTION
- mode: `config`
```config
url-filter URL-LIST SEQ DIRECTION
no url-filter URL-LIST SEQ DIRECTION
```

### url-filter cache size SIZE
- mode: `config`
```config
url-filter cache size SIZE
no url-filter cache size
```

### url-filter cache timeout TIMEOUT
- mode: `config`
```config
url-filter cache timeout TIMEOUT
no url-filter cache timeout
```

### LIST
- mode: `config`
```config
LIST
url-filter group GROUP ip access-list ACCESS-
no url-filter group GROUP ip access-list
```

### url-filter ignore ip access-list ACCESS-LIST
- mode: `config`
```config
url-filter ignore ip access-list ACCESS-LIST
no url-filter ignore ip access-list
```

### url-filter license update
- mode: `config`
```config
url-filter license update
```

### command_8
- mode: `config-if`
```config
url-filter reject-action { none | local INTERFACE |
redirect URL }
no url-filter reject-action
```

### url-list URL-LIST TYPE {domain DOMAIN |
- mode: `config`
```config
url-list URL-LIST TYPE {domain DOMAIN |
ip ADDRESS | any}
no url-list URL-LIST TYPE [domain DOMAIN |
ip ADDRESS | any]
```

### reject category [ID]
- mode: `config`
```config
reject category [ID]
no reject category
```

### reject group GROUP category ID
- mode: `config`
```config
reject group GROUP category ID
no reject group GROUP category
```

### reject no-category
- mode: `config`
```config
reject no-category
no reject no-category
```

### reject no-response
- mode: `config`
```config
reject no-response
no reject no-response
```

### show url-filter cache
- mode: `exec`
```config
show url-filter cache
```

### show url-filter server
- mode: `exec`
```config
show url-filter server
```

### show url-filter statistics
- mode: `exec`
```config
show url-filter statistics
```

### clear url-filter cache
- mode: `config`
```config
clear url-filter cache
```

### clear url-filter server
- mode: `config`
```config
clear url-filter server
```

### clear url-filter statistics
- mode: `config`
```config
clear url-filter statistics
```

