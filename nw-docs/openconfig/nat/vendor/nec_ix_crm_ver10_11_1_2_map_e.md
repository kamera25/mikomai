---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-nec_ix-crm_ver10_11_1_2-map_e
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: nat
category: configuration
command_type: configure
openconfig_paths:
- /nat
yang_modules:
- nat/openconfig-nat.yang
parent_index: openconfig/nat/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- nat
- nec_ix
- napt
- pat
- masquerade
- ip nat
- translation
- nec
- univerge
- network
- address
- map-e
- crm
- ver10
- show
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: nat | Mode: repo]
[OpenConfig: /nat]
[ParentIndex: openconfig/nat/INDEX.md]

# NEC UNIVERGE IX Network Address Translation (NAT) / MAP-E (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Network Address Translation (NAT) (/nat)
- 抽出コマンドテンプレート数: 3, 制約ルール数: 0
- 章: MAP-E

## コマンドテンプレート
### show map-e status
- mode: `exec`
```config
show map-e status
```

### clear map-e status[INTERFACE]
- mode: `config`
```config
clear map-e status[INTERFACE]
```

### clear map-e statistics [INTERFACE]
- mode: `config`
```config
clear map-e statistics [INTERFACE]
```

