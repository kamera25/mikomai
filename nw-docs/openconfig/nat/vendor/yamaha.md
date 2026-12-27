---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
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
- yamaha
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: nat | Mode: repo]
[OpenConfig: /nat/instances/instance]
[ParentIndex: openconfig/nat/INDEX.md]

# yamaha — Network Address Translation (NAT) IR

## 共通概念
- Yamaha RTXでのIPマスカレード(NAPT)設定

## コマンドテンプレート
### IPマスカレード
- mode: `admin_config`
```config
nat descriptor type {{desc_id}} masquerade
ip {{wan_if}} nat descriptor {{desc_id}}
```
