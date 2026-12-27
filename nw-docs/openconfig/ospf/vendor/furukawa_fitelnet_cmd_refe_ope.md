---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: ospf
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/ospfv2
yang_modules:
- ospf/openconfig-ospf-area-interface.yang
- ospf/openconfig-ospf-area.yang
- ospf/openconfig-ospf-common.yang
- ospf/openconfig-ospf-global.yang
- ospf/openconfig-ospf-policy.yang
parent_index: openconfig/ospf/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- ospf
- furukawa_fitelnet
- ospfv2
- ospfv3
- area
- router-id
- lsa
- furukawa
- fitelnet
- cmd
- refe
- ope
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# Furukawa Fitelnet OSPFv2 / OSPFv3 (cmd refe ope)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 47, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config-if`
```config
clear ip ospf [vrf <VRF名> | all] [< インスタンス番号 >] neighbor <OSPF ネイバー> [interface <インタフェース名>
```

### clear ip ospf process [< プロセス ID>] [moff]
- mode: `config`
```config
clear ip ospf process [< プロセス ID>] [moff]
```

### command_3
- mode: `config`
```config
clear ip ospf [vrf <VRF名>] redistribute {* | < インスタンス番号 >} [moff]
191
```

### clear ip ospf statistics
- mode: `config`
```config
clear ip ospf statistics
```

### show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all]
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all]
192
```

### show ip ospf [vrf <VRF名 > | all] bad-checksum
- mode: `exec`
```config
show ip ospf [vrf <VRF名 > | all] bad-checksum
194
```

### command_7
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] border-routers
195
```

### command_8
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database
196
```

### command_9
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database asbr-summary [<IPv4 アドレス >] [adv-router <IPv4
```

### command_10
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database database-summary
199
```

### command_11
- mode: `exec`
```config
show ip ospf [[vrf <VRF名 >] [< インスタンス番号 >] | all] database external [<IPv4 アドレス >] [adv-router <IPv4 アド
```

### command_12
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database max-age
```

### command_13
- mode: `exec`
```config
show ip ospf [[vrf <VRF名 >] [< インスタンス番号>] | all] database network [<IPv4 アドレス >] [adv-router <IPv4 アド
```

### command_14
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database nssa-external [<IPv4 アドレス >] [adv-router <IPv4
```

### command_15
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database opaque-area [<IPv4 アドレス >] [adv-router <IPv4
```

### command_16
- mode: `exec`
```config
show ip ospf [[vrf <VRF名 >] [< インスタンス番号>] | all] database opaque-as [<IPv4 アドレス >] [adv-router <IPv4 ア
```

### command_17
- mode: `exec`
```config
show ip ospf [vrf <VRF名>] [< インスタンス番号>] database opaque-link [<IPv4 アドレス >] [adv-router <IPv4 アドレ
```

### command_18
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database router [<IPv4 アドレス >] [adv-router <IPv4 アドレ
```

### command_19
- mode: `exec`
```config
show ip ospf [vrf <VRF名 >] [< インスタンス番号 >] database self-originate
```

### command_20
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号 >] | all] database summary [<IPv4 アドレス >] [adv-router <IPv4 アド
```

### command_21
- mode: `exec`
```config
show ip ospf [vrf <VRF名 >] [< インスタンス番号 >] interface [< インタフェース名> < インタフェース番号>]
213
```

### command_22
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] neighbor [<OSPF ネイバー> [detail] | [detail] all | interface <
```

### show ip ospf protocol
- mode: `exec`
```config
show ip ospf protocol
```

### command_24
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] route
```

### show ip ospf [< インスタンス番号>] te-database
- mode: `exec`
```config
show ip ospf [< インスタンス番号>] te-database
```

### show ip ospf [< インスタンス番号>] trap
- mode: `exec`
```config
show ip ospf [< インスタンス番号>] trap
```

### command_27
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] virtual-links
222
```

### command_28
- mode: `config-if`
```config
clear ipv6 ospf neighbor <OSPF ネイバー> [interface < インタフェース名> < インタフェース番号 >] [virtual-link]
```

### clear ipv6 ospf process
- mode: `config`
```config
clear ipv6 ospf process
```

### clear ipv6 ospf statistics
- mode: `config`
```config
clear ipv6 ospf statistics
```

### show ipv6 ospf
- mode: `exec`
```config
show ipv6 ospf
```

### show ipv6 ospf database
- mode: `exec`
```config
show ipv6 ospf database
```

### show ipv6 ospf database database-summary
- mode: `exec`
```config
show ipv6 ospf database database-summary
```

### command_34
- mode: `exec`
```config
show ipv6 ospf database external [adv-router <IPv4 アドレス >]
```

### command_35
- mode: `exec`
```config
show ipv6 ospf database inter-prefix [adv-router <IPv4 アドレス >]
229
```

### command_36
- mode: `exec`
```config
show ipv6 ospf database inter-router [adv-router <IPv4 アドレス >]
```

### command_37
- mode: `exec`
```config
show ipv6 ospf database intra-prefix [adv-router <IPv4 アドレス >]
```

### command_38
- mode: `exec`
```config
show ipv6 ospf database link [adv-router <IPv4 アドレス >]
```

### command_39
- mode: `exec`
```config
show ipv6 ospf database network [adv-router <IPv4 アドレス >]
```

### command_40
- mode: `exec`
```config
show ipv6 ospf database router [adv-router <IPv4 アドレス >]
```

### command_41
- mode: `exec`
```config
show ipv6 ospf interface [< インタフェース名 > < インタフェース番号>]
```

### command_42
- mode: `exec`
```config
show ipv6 ospf neighbor [< インタフェース名> < インタフェース番号> | <OSPF ネイバー >] [detail]
238
```

### show ipv6 ospf route
- mode: `exec`
```config
show ipv6 ospf route
```

### show ipv6 ospf summary-prefix
- mode: `exec`
```config
show ipv6 ospf summary-prefix
```

### show ipv6 ospf topology
- mode: `exec`
```config
show ipv6 ospf topology
```

### show ipv6 ospf trap
- mode: `exec`
```config
show ipv6 ospf trap
```

### show ipv6 ospf virtual-links
- mode: `exec`
```config
show ipv6 ospf virtual-links
```

