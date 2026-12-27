---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: policy-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: policy
category: configuration
command_type: configure
openconfig_paths:
- /routing-policy
yang_modules:
- policy/openconfig-policy-types.yang
- policy/openconfig-routing-policy.yang
parent_index: openconfig/policy/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- policy
- furukawa_fitelnet
- routing-policy
- route-map
- prefix-list
- prefix-set
- community
- furukawa
- fitelnet
- routing
- cmd
- refe
- config
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: policy | Mode: repo]
[OpenConfig: /routing-policy]
[ParentIndex: openconfig/policy/INDEX.md]

# Furukawa Fitelnet Routing Policy (cmd refe config)

## 共通概念
- OpenConfig領域: Routing Policy (/routing-policy)
- 抽出コマンドテンプレート数: 1, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
route-map <route-map名 > {permit | deny} < シーケンス番号 >
no route-map <route-map名> {{permit | deny} < シーケンス番号 > | *}
```

