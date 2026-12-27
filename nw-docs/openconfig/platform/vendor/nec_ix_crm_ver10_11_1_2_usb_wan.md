---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-nec_ix-crm_ver10_11_1_2-usb_wan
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
- usb-wan
- crm
- ver10
- auto-connect
- connect
- forced-disconnect-time
- idle-time
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# NEC UNIVERGE IX Platform Hardware & Inventory / USB-WAN (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Platform Hardware & Inventory (/components/component)
- 抽出コマンドテンプレート数: 15, 制約ルール数: 0
- 章: USB-WAN

## コマンドテンプレート
### auto-connect
- mode: `config`
```config
auto-connect
no auto-connect
```

### connect [INTERFACE-NAME]
- mode: `config`
```config
connect [INTERFACE-NAME]
```

### forced-disconnect-time TIME
- mode: `config`
```config
forced-disconnect-time TIME
no forced-disconnect-time
```

### idle-time TIME [DIRECTION]
- mode: `config`
```config
idle-time TIME [DIRECTION]
no idle-time
```

### mobile cid CID pdp {ip | ppp}
- mode: `config`
```config
mobile cid CID pdp {ip | ppp}
apn ACCESS-POINT-NAME
no mobile cid CID
```

### mobile cid-clean
- mode: `config`
```config
mobile cid-clean
```

### mobile mode 3g-only
- mode: `config`
```config
mobile mode 3g-only
no mobile mode
```

### mobile mode hsplus
- mode: `config`
```config
mobile mode hsplus
no mobile mode
```

### mobile mode lte-only
- mode: `config`
```config
mobile mode lte-only
no mobile mode
```

### mobile number NUMBER
- mode: `config`
```config
mobile number NUMBER
no mobile number
```

### mobile pin-auth {enable | disable} PINCODE
- mode: `config`
```config
mobile pin-auth {enable | disable} PINCODE
```

### mobile pin-code {plain PLAIN-PINCODE
- mode: `config`
```config
mobile pin-code {plain PLAIN-PINCODE
| secret ENC-PINCODE}
no mobile pin-code
```

### mobile puk PLAIN-PINCODE PLAIN-PUKCODE
- mode: `config`
```config
mobile puk PLAIN-PINCODE PLAIN-PUKCODE
```

### show mobile history [DEVICE]
- mode: `exec`
```config
show mobile history [DEVICE]
```

### clear mobile history [DEVICE]
- mode: `config`
```config
clear mobile history [DEVICE]
```

