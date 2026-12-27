---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ipv6_prefix_list
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: interfaces
category: configuration
command_type: configure
openconfig_paths:
- /interfaces/interface
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- interfaces
- nec_ix
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- nec
- univerge
- addressing
- ipv6プレフィックスリスト
- crm
- ver10
- show
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / IPv6プレフィックスリスト (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 3, 制約ルール数: 0
- 章: IPv6プレフィックスリスト

## コマンドテンプレート
### ipv6 prefix-list NAME SEQ-NUMBER ACCESS-
- mode: `config`
```config
ipv6 prefix-list NAME SEQ-NUMBER ACCESS-
TYPE
{any | PREFIX/PREFIX-LEN
```

### show ipv6 prefix-list [NAME]
- mode: `exec`
```config
show ipv6 prefix-list [NAME]
```

### clear ipv6 prefix-list NAME
- mode: `config`
```config
clear ipv6 prefix-list NAME
```

