---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: ISR
domain: nat
category: configuration
command_type: ir_reference
openconfig_paths:
- /nat/instances/instance
yang_modules:
- nat/openconfig-nat.yang
parent_index: openconfig/nat/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- nat
- napt
- pat
- masquerade
- ip nat
- translation
- pool
- マスカレード
- アドレス変換
- ポートフォワード
- cisco_ios
parameters: []
constraints:
- id: cisco-nat-inside-outside-conflict
  kind: conflicts_with
  severity: error
  when: ^\s*ip nat inside\s*$
  target: ^\s*ip nat outside\s*$
  reason: 同一インターフェースに ip nat inside と outside を同時設定しない
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: nat | Mode: repo]
[OpenConfig: /nat/instances/instance]
[ParentIndex: openconfig/nat/INDEX.md]

# cisco_ios — Network Address Translation (NAT) IR

## 共通概念
- NAT inside/outsideインターフェースの排他関係と変換設定

## 制約ルール (IR Validation)
- [error] `cisco-nat-inside-outside-conflict` (conflicts_with): when `^\s*ip nat inside\s*$` -> `^\s*ip nat outside\s*$` — 同一インターフェースに ip nat inside と outside を同時設定しない

## コマンドテンプレート
### PAT/NAPT
- mode: `config`
```config
ip nat inside source list {{acl_id}} interface {{out_if}} overload
```
