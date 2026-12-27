---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-yamaha
brand: yamaha
os_version: Rev.15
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
- yamaha
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# yamaha — Platform Hardware & Inventory IR

## 共通概念
- ファームウェア/機器状態確認

## コマンドテンプレート
### 環境確認
- mode: `exec`
```config
show environment
```
