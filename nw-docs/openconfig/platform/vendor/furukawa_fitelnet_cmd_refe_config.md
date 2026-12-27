---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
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
- config
- alarm
- environment
- cpu
- physical
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# Furukawa Fitelnet Platform Hardware & Inventory (cmd refe config)

## 共通概念
- OpenConfig領域: Platform Hardware & Inventory (/components/component)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0

## コマンドテンプレート
### alarm auto-ack
- mode: `config`
```config
alarm auto-ack
no alarm auto-ack
```

### environment profile
- mode: `config`
```config
environment profile
no environment profile
```

### command_3
- mode: `config`
```config
cpu utilization <警告レベル > threshold percent < 警報発生値> hysteresis < オフセット値>
no cpu utilization <警告レベル > threshold [percent <警報発生値 > hysteresis < オフセット値 >]
```

### command_4
- mode: `config`
```config
physical memory <警告レベル > threshold {percent | size} < 警報発生値 > hysteresis < オフセット値> [remain]
no physical memory <警告レベル > threshold [{percent | size} < 警報発生値> hysteresis < オフセット値> [remain]]
```

### fan alarm-status severity < シビリティ値>
- mode: `config`
```config
fan alarm-status severity < シビリティ値>
no fan alarm-status [severity < シビリティ値 >]
```

### command_6
- mode: `config`
```config
port-module gigaethernet < インタフェース番号> alarm-status severity < シビリティ値>
no port-module gigaethernet < インタフェース番号 > alarm-status [severity <シビリティ値>]
```

### command_7
- mode: `config`
```config
temp-sensor < センサー番号 > expected temperature {< しきい値 > | implicit} severity < シビリティ値>
no temp-sensor < センサー番号> expected temperature [{< しきい値 > | implicit} severity < シビリティ値 > ]
```

### command_8
- mode: `config`
```config
slot port-module gigaethernet < インターフェース番号> expected status {none |{occupied | vacant} severity < シビリティ
```

### command_9
- mode: `config`
```config
hardware-fault-detection action {none | halt | reboot}
no hardware-fault-detection action [{none | halt | reboot}]
```

### command_10
- mode: `config`
```config
hardware-fault-detection level-up interval <監視間隔> iteration < 連続検出回数 >
no hardware-fault-detection level-up
```

