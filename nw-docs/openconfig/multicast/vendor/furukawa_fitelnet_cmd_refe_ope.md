---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: multicast-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: multicast
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/pim
yang_modules:
- multicast/openconfig-igmp-types.yang
- multicast/openconfig-igmp.yang
- multicast/openconfig-pim-types.yang
- multicast/openconfig-pim.yang
parent_index: openconfig/multicast/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- multicast
- furukawa_fitelnet
- pim
- igmp
- rendezvous-point
- マルチキャスト
- furukawa
- fitelnet
- cmd
- refe
- ope
- igmp-proxy
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: multicast | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/pim]
[ParentIndex: openconfig/multicast/INDEX.md]

# Furukawa Fitelnet Multicast (PIM / IGMP) (cmd refe ope)

## 共通概念
- OpenConfig領域: Multicast (PIM / IGMP) (/network-instances/network-instance/protocols/protocol/pim)
- 抽出コマンドテンプレート数: 5, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
igmp-proxy disable-upstream < インタフェース名> < インタフェース番号 >
no igmp-proxy disable-upstream < インタフェース名 > < インタフェース番号>
```

### command_2
- mode: `exec`
```config
show ip mroute [all | vrf <VRF名>] [[ ソースアドレス ] < グループアドレス >]
635
```

### command_3
- mode: `exec`
```config
show ip igmp [all | vrf <VRF名 >] interface [< インタフェース名> < インタフェース番号>]
```

### command_4
- mode: `exec`
```config
show ip igmp [all | vrf <VRF名 >] statistics [all-interface | < インタフェース名> < インタフェース番号 >]
```

### command_5
- mode: `exec`
```config
show ip igmp [all | vrf <VRF名 >] group statistics [< インタフェース名 > < インタフェース番号>]
```

