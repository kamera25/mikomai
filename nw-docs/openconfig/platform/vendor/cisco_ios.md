---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: All
domain: platform
category: operational
command_type: ir_reference
openconfig_paths:
- /components/component
yang_modules:
- platform/openconfig-platform-boot-loader.yang
- platform/openconfig-platform-common.yang
- platform/openconfig-platform-controller-card.yang
- platform/openconfig-platform-cpu.yang
- platform/openconfig-platform-ext.yang
parent_index: openconfig/platform/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- platform
- component
- chassis
- linecard
- fan
- psu
- power
- cpu
- memory
- temperature
- transceiver
- sfp
- hardware
- serial
- version
- show version
- 筐体
- 電源
- ファン
- 温度
- ハードウェア
- メモリ
- cisco_ios
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# cisco_ios — Platform Hardware & Inventory IR

## 共通概念
- OSバージョン・ハードウェア情報確認

## コマンドテンプレート
### バージョン確認
- mode: `exec`
```config
show version
```
