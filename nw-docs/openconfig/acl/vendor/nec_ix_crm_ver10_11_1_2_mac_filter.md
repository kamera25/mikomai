---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-nec_ix-crm_ver10_11_1_2-mac_filter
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
- macフィルタ
- crm
- ver10
- show
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# NEC UNIVERGE IX Access Control Lists (ACL) / MACフィルタ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 3, 制約ルール数: 0
- 章: MACフィルタ

## コマンドテンプレート
### filter ACCESS-LIST-NAME SEQUENCE-
- mode: `config`
```config
filter ACCESS-LIST-NAME SEQUENCE-
NUMBER DIRECTION [suppress-logging]
no filter ACCESS-LIST-NAME SEQUENCE-
NUMBER DIRECTION [suppress-logging]
```

### show filter [INTERFACE]
- mode: `exec`
```config
show filter [INTERFACE]
```

### clear filter hit-count [INTERFACE]
- mode: `config`
```config
clear filter hit-count [INTERFACE]
```

