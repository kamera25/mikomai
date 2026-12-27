---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst / ISR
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
- cisco_ios
parameters: []
constraints:
- id: cisco-acl-binding-requires-def
  kind: requires
  severity: warning
  when: ip access-group\s+\S+\s+(?:in|out)
  target: (?:ip access-list|access-list)\s+
  reason: ip access-group 適用時は対象 ACL 定義が存在する必要がある
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: acl | Mode: repo]
[OpenConfig: /acl/acl-sets/acl-set/acl-entries/acl-entry]
[ParentIndex: openconfig/acl/INDEX.md]

# cisco_ios — Access Control Lists (ACL) IR

## 共通概念
- ACLルール定義とインターフェースへのin/out適用

## 制約ルール (IR Validation)
- [warning] `cisco-acl-binding-requires-def` (requires): when `ip access-group\s+\S+\s+(?:in|out)` -> `(?:ip access-list|access-list)\s+` — ip access-group 適用時は対象 ACL 定義が存在する必要がある

## コマンドテンプレート
### 拡張ACL
- mode: `config`
```config
ip access-list extended {{acl_name}}
 permit tcp any any eq {{port}}
```
