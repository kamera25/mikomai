---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-nec_ix-crm_ver10_11_1_2-usb_memory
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
- usbメモリ
- crm
- ver10
- usbmem
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# NEC UNIVERGE IX Platform Hardware & Inventory / USBメモリ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Platform Hardware & Inventory (/components/component)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0
- 章: USBメモリ

## コマンドテンプレート
### usbmem authentication [vendor-id VENDOR-ID]
- mode: `config`
```config
usbmem authentication [vendor-id VENDOR-ID]
```

### usbmem button enable
- mode: `config`
```config
usbmem button enable
no usbmem button enable
```

### usbmem command {DEVICE-NAME
- mode: `config`
```config
usbmem command {DEVICE-NAME
| file usbmemX[.Y]:PATH/FILENAME}
```

### usbmem command stop-request
- mode: `config`
```config
usbmem command stop-request
```

### usbmem copy DEVICE-NAME
- mode: `config`
```config
usbmem copy DEVICE-NAME
```

### usbmem eject DEVICE-NAME
- mode: `config`
```config
usbmem eject DEVICE-NAME
```

### usbmem enable
- mode: `config`
```config
usbmem enable
no usbmem enable
```

### usbmem restore DEVICE-NAME
- mode: `config`
```config
usbmem restore DEVICE-NAME
```

### usbmem revert-config
- mode: `config`
```config
usbmem revert-config
```

### show usbmem
- mode: `exec`
```config
show usbmem
```

