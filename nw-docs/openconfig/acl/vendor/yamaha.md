---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
domain: acl
category: configuration
command_type: ir_reference
openconfig_paths:
- /acl/acl-sets/acl-set/acl-entries/acl-entry
yang_modules:
- acl/openconfig-acl.yang
- acl/openconfig-icmpv4-types.yang
- acl/openconfig-icmpv6-types.yang
- acl/openconfig-packet-match-types.yang
- acl/openconfig-packet-match.yang
parent_index: openconfig/acl/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- acl
- access-list
- filter
- permit
- deny
- firewall
- アクセスリスト
- フィルタ
- パケットフィルタ
- yamaha
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: acl | Mode: repo]
[OpenConfig: /acl/acl-sets/acl-set/acl-entries/acl-entry]
[ParentIndex: openconfig/acl/INDEX.md]

# yamaha — Access Control Lists (ACL) IR

## 共通概念
- Yamaha RTXの ip filter 定義と secure filter 適用

## コマンドテンプレート
### IPフィルタ
- mode: `admin_config`
```config
ip filter {{filter_id}} pass * * tcp * {{port}}
```
