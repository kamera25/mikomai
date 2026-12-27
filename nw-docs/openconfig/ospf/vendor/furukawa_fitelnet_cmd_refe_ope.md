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
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# Furukawa Fitelnet OSPFv2 / OSPFv3 (cmd refe ope)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 64, 制約ルール数: 0

## コマンドテンプレート
### show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all]
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all]
```

### command_2
- mode: `config-router`
```config
OSPF Routing Process 10, Router ID: xxx.xxx.xxx.xxx
```

### OSPF Graceful Restart
- mode: `config`
```config
OSPF Graceful Restart
```

### show ip ospf [vrf <VRF名 > | all] bad-checksum
- mode: `exec`
```config
show ip ospf [vrf <VRF名 > | all] bad-checksum
```

### command_5
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] border-routers
```

### OSPF process 10
- mode: `config`
```config
OSPF process 10
```

### command_7
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database
```

### OSPF Router process 10 with ID (xxx.xxx.xxx.xxx)
- mode: `config-router`
```config
OSPF Router process 10 with ID (xxx.xxx.xxx.xxx)
```

### show ip ospf database asbr-summary
- mode: `exec`
```config
show ip ospf database asbr-summary
```

### command_10
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database asbr-summary [<IPv4 アドレス >] [adv-router <IPv4
```

### command_11
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database database-summary
```

### command_12
- mode: `config`
```config
OSPF Routing Process 10 with ID (xxx.xxx.xxx.xxx)
```

### show ip ospf database external
- mode: `exec`
```config
show ip ospf database external
```

### command_14
- mode: `exec`
```config
show ip ospf [[vrf <VRF名 >] [< インスタンス番号 >] | all] database external [<IPv4 アドレス >] [adv-router <IPv4 アド
```

### show ip ospf database max-age
- mode: `exec`
```config
show ip ospf database max-age
```

### command_16
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database max-age
```

### command_17
- mode: `exec`
```config
show ip ospf [[vrf <VRF名 >] [< インスタンス番号>] | all] database network [<IPv4 アドレス >] [adv-router <IPv4 アド
```

### show ip ospf database nssa-external
- mode: `exec`
```config
show ip ospf database nssa-external
```

### command_19
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database nssa-external [<IPv4 アドレス >] [adv-router <IPv4
```

### command_20
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database opaque-area [<IPv4 アドレス >] [adv-router <IPv4
```

### command_21
- mode: `exec`
```config
show ip ospf [[vrf <VRF名 >] [< インスタンス番号>] | all] database opaque-as [<IPv4 アドレス >] [adv-router <IPv4 ア
```

### show ip ospf database opaque-link
- mode: `exec`
```config
show ip ospf database opaque-link
```

### command_23
- mode: `exec`
```config
show ip ospf [vrf <VRF名>] [< インスタンス番号>] database opaque-link [<IPv4 アドレス >] [adv-router <IPv4 アドレ
```

### show ip ospf database router
- mode: `exec`
```config
show ip ospf database router
```

### command_25
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] database router [<IPv4 アドレス >] [adv-router <IPv4 アドレ
```

### command_26
- mode: `exec`
```config
show ip ospf [vrf <VRF名 >] [< インスタンス番号 >] database self-originate
```

### command_27
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号 >] | all] database summary [<IPv4 アドレス >] [adv-router <IPv4 アド
```

### command_28
- mode: `exec`
```config
show ip ospf [vrf <VRF名 >] [< インスタンス番号 >] interface [< インタフェース名> < インタフェース番号>]
```

### Interface MTU is 1500
- mode: `config-if`
```config
Interface MTU is 1500
Interface OSPF MTU is 8900
```

### Interface MTU is 33184
- mode: `config-if`
```config
Interface MTU is 33184
Interface OSPF MTU is not configured
```

### command_31
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] neighbor [<OSPF ネイバー> [detail] | [detail] all | interface <
```

### OSPF process 10:
- mode: `config`
```config
OSPF process 10:
```

### show ip ospf protocol
- mode: `exec`
```config
show ip ospf protocol
```

### command_34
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

### OSPF Router process 10
- mode: `config-router`
```config
OSPF Router process 10
OSPF support traps
```

### command_38
- mode: `exec`
```config
show ip ospf [[vrf <VRF名>] [< インスタンス番号>] | all] virtual-links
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

### command_42
- mode: `exec`
```config
show ipv6 ospf database external [adv-router <IPv4 アドレス >]
```

### show ipv6 ospf database inter-prefix
- mode: `exec`
```config
show ipv6 ospf database inter-prefix
```

### command_44
- mode: `exec`
```config
show ipv6 ospf database inter-prefix [adv-router <IPv4 アドレス >]
```

### show ipv6 ospf database inter-router
- mode: `exec`
```config
show ipv6 ospf database inter-router
```

### command_46
- mode: `exec`
```config
show ipv6 ospf database inter-router [adv-router <IPv4 アドレス >]
```

### command_47
- mode: `exec`
```config
show ipv6 ospf database intra-prefix [adv-router <IPv4 アドレス >]
```

### show ipv6 ospf database link
- mode: `exec`
```config
show ipv6 ospf database link
```

### command_49
- mode: `exec`
```config
show ipv6 ospf database link [adv-router <IPv4 アドレス >]
```

### show ipv6 ospf database network
- mode: `exec`
```config
show ipv6 ospf database network
```

### command_51
- mode: `exec`
```config
show ipv6 ospf database network [adv-router <IPv4 アドレス >]
```

### show ipv6 ospf database router
- mode: `exec`
```config
show ipv6 ospf database router
```

### command_53
- mode: `exec`
```config
show ipv6 ospf database router [adv-router <IPv4 アドレス >]
```

### Interface ID: 1
- mode: `config-if`
```config
Interface ID: 1
```

### command_55
- mode: `exec`
```config
show ipv6 ospf interface [< インタフェース名 > < インタフェース番号>]
```

### command_56
- mode: `config-if`
```config
Interface ID 1,Instance ID 0, Area xxx.xxx.xxx.xxx
```

### Interface Address xxxx:xx::x
- mode: `config-if`
```config
Interface Address xxxx:xx::x
```

### command_58
- mode: `exec`
```config
show ipv6 ospf neighbor [< インタフェース名> < インタフェース番号> | <OSPF ネイバー >] [detail]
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

### command_64
- mode: `config-if`
```config
Interface ID 2147483649 (0x80000001), Cost of using 10
```

