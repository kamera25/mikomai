---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bfd-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: bfd
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/bfd
yang_modules:
- bfd/openconfig-bfd.yang
parent_index: openconfig/bfd/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- bfd
- furukawa_fitelnet
- bidirectional forwarding
- 障害検知
- 高速検知
- furukawa
- fitelnet
- bidirectional
- forwarding
- detection
- cmd
- refe
- ope
- clear
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: bfd | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bfd]
[ParentIndex: openconfig/bfd/INDEX.md]

# Furukawa Fitelnet Bidirectional Forwarding Detection (BFD) (cmd refe ope)

## 共通概念
- OpenConfig領域: Bidirectional Forwarding Detection (BFD) (/network-instances/network-instance/protocols/protocol/bfd)
- 抽出コマンドテンプレート数: 3, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config-if`
```config
clear bfd session [{<BFD ネイバー> | interface port-channel < インタフェース番号>}] [vrf <VRF名>]
```

### command_2
- mode: `config-if`
```config
clear bfd statistics [<BFD ネイバー>] [interface port-channel < インタフェース番号>] [vrf <VRF名 >]
451
```

### command_3
- mode: `exec`
```config
show bfd session [{<BFD ネイバー1> [vrf <VRF 名>]|interface port-channel < インタフェース番号 >}] [detail]
show bfd session <BFD ネイバー2> [interface port-channel < インタフェース番号 >][vrf <VRF名 >] [detail]
452
```

