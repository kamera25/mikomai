---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-nec_ix-crm_ver10_11_1_2-usb
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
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
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- platform
- nec_ix
- component
- chassis
- linecard
- fan
- psu
- nec
- univerge
- hardware
- inventory
- usb
- crm
- ver10
- reset
- shutdown
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# NEC UNIVERGE IX Platform Hardware & Inventory / USB (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Platform Hardware & Inventory (/components/component)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0
- 章: USB

## コマンドテンプレート
### reset [DEVICE-NAME]
- mode: `config`
```config
reset [DEVICE-NAME]
```

### shutdown
- mode: `config`
```config
shutdown
no shutdown
```

### usb cpu-limit LIMIT
- mode: `config`
```config
usb cpu-limit LIMIT
no usb cpu-limit
USB
```

### usb host-reset
- mode: `config`
```config
usb host-reset
```

