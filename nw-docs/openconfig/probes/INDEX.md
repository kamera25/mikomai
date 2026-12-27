---
schema: mikomai-ir-v1
doc_type: openconfig_index
id: openconfig-index-probes
domain: probes
category: openconfig_index
command_type: index
openconfig_paths:
- /probes
yang_modules:
- probes/openconfig-probes-types.yang
- probes/openconfig-probes.yang
parent_index: openconfig/INDEX.md
children:
  cisco_ios:
  - vendor/cisco_ios.md
  yamaha:
  - vendor/yamaha.md
ingest_mode: repo
copyright_safe: true
keywords:
- probe
- ping
- traceroute
- sla
- 疎通確認
- 疎通試験
---

[Schema: mikomai-ir-v1 | DocType: openconfig_index | Brand: vendor_neutral | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/INDEX.md]
[TreeLink: brand=cisco_ios path=vendor/cisco_ios.md]
[TreeLink: brand=yamaha path=vendor/yamaha.md]

# OpenConfig Index: Active Probes (Ping / Traceroute) (probes)

## 共通概念
- 領域概要: 能動疎通試験（Ping/Traceroute）
- ルートYANGパス: `/probes`
- 網羅YANGモジュール数: 2

## 対象 OpenConfig YANG モジュール
- `probes/openconfig-probes-types.yang`
- `probes/openconfig-probes.yang`

## ベンダー別IRリンク
- **cisco_ios**:
  - `vendor/cisco_ios.md`
- **yamaha**:
  - `vendor/yamaha.md`
