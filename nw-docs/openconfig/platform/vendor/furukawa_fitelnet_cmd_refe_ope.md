---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: platform
category: operational
command_type: configure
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- platform
- furukawa_fitelnet
- component
- chassis
- linecard
- fan
- psu
- furukawa
- fitelnet
- hardware
- inventory
- cmd
- refe
- ope
- usb
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# Furukawa Fitelnet Platform Hardware & Inventory (cmd refe ope)

## 共通概念
- OpenConfig領域: Platform Hardware & Inventory (/components/component)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0

## コマンドテンプレート
### usb reset <USB ポート番号> [wait < 電源供給停止時間>]
- mode: `config`
```config
usb reset <USB ポート番号> [wait < 電源供給停止時間>]
```

### usb detach <USB ポート番号 >
- mode: `config`
```config
usb detach <USB ポート番号 >
```

### usb attach <USB ポート番号>
- mode: `config`
```config
usb attach <USB ポート番号>
```

### show usb-ethernet information
- mode: `exec`
```config
show usb-ethernet information
```

### clear tempsensor
- mode: `config`
```config
clear tempsensor
```

### set current-alarm id <ID> acked [moff]
- mode: `config`
```config
set current-alarm id <ID> acked [moff]
```

### show current-alarm
- mode: `exec`
```config
show current-alarm
```

### command_8
- mode: `exec`
```config
show eventlog [reverse | after <hh:mm> <month> <day> <year> | before <hh.mm> <month> <day> <year>]
```

