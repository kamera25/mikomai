---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ate-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: ate
category: reference
command_type: configure
openconfig_paths:
- /flows
yang_modules:
- ate/openconfig-ate-flow.yang
- ate/openconfig-ate-intf.yang
parent_index: openconfig/ate/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- ate
- yamaha
- flow
- traffic generator
- テスト
- rtx
- automated
- test
- equipment
- cmdref
- dashboard
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: ate | Mode: repo]
[OpenConfig: /flows]
[ParentIndex: openconfig/ate/INDEX.md]

# Yamaha RTX Automated Test Equipment (ATE) (cmdref)

## 共通概念
- OpenConfig領域: Automated Test Equipment (ATE) (/flows)
- 抽出コマンドテンプレート数: 1, 制約ルール数: 0

## コマンドテンプレート
### dashboard accumulate type sw
- mode: `admin_config`
```config
dashboard accumulate type sw
no dashboard accumulate type [sw]
```

