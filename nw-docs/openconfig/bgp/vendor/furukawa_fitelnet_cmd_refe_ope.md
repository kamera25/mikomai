---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: bgp
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/bgp
yang_modules:
- bgp/openconfig-bgp-common-multiprotocol.yang
- bgp/openconfig-bgp-common-structure.yang
- bgp/openconfig-bgp-common.yang
- bgp/openconfig-bgp-errors.yang
- bgp/openconfig-bgp-global.yang
parent_index: openconfig/bgp/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- bgp
- furukawa_fitelnet
- neighbor
- peer-group
- as-number
- route-reflector
- ebgp
- furukawa
- fitelnet
- border
- gateway
- protocol
- cmd
- refe
- ope
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# Furukawa Fitelnet Border Gateway Protocol (BGP) (cmd refe ope)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 44, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
clear ip bgp < セッション > [vrf <VRF名 >] [< アドレスファミリー >] [[soft] in|out]
clear ip bgp [vrf <VRF名>] [< アドレスファミリー>] table-map
```

### clear ip bgp treat-as-withdraw
- mode: `config`
```config
clear ip bgp treat-as-withdraw
```

### clear ip bgp redistribute <対象経路> [vrf <VRF名 >]
- mode: `config`
```config
clear ip bgp redistribute <対象経路> [vrf <VRF名 >]
245
```

### clear ip bgp statistics
- mode: `config`
```config
clear ip bgp statistics
```

### show ip bgp attribute-info
- mode: `exec`
```config
show ip bgp attribute-info
```

### show ip bgp cidr-only
- mode: `exec`
```config
show ip bgp cidr-only
```

### command_7
- mode: `exec`
```config
show ip bgp community [< コミュニティ >] [< コミュニティ >] [exact-match]
248
```

### show ip bgp community-info
- mode: `exec`
```config
show ip bgp community-info
```

### command_9
- mode: `exec`
```config
show ip bgp community-list {< コミュニティリスト番号>|<コミュニティリスト名>} [exact-match]
```

### show ip bgp dampening parameters
- mode: `exec`
```config
show ip bgp dampening parameters
```

### show ip bgp dampened-paths
- mode: `exec`
```config
show ip bgp dampened-paths
```

### show ip bgp filter-list <AS-PATH リスト名 >
- mode: `exec`
```config
show ip bgp filter-list <AS-PATH リスト名 >
```

### show ip bgp flap-statistics
- mode: `exec`
```config
show ip bgp flap-statistics
```

### command_14
- mode: `exec`
```config
show ip bgp ipv4 unicast [< ネットワークアドレス > [longer-prefixes]]
```

### show ip bgp [< ネットワークアドレス > [longer-prefixes]]
- mode: `exec`
```config
show ip bgp [< ネットワークアドレス > [longer-prefixes]]
```

### command_16
- mode: `exec`
```config
show ip bgp [ipv4 unicast] neighbors [<BGP ピア >] [<対象経路 >]
```

### show ip bgp [ipv4 unicast] paths
- mode: `exec`
```config
show ip bgp [ipv4 unicast] paths
```

### show ip bgp prefix-list < プレフィックス名 >
- mode: `exec`
```config
show ip bgp prefix-list < プレフィックス名 >
263
```

### show ip bgp regexp <正規表現 >
- mode: `exec`
```config
show ip bgp regexp <正規表現 >
```

### show ip bgp scan [detail]
- mode: `exec`
```config
show ip bgp scan [detail]
```

### show ip bgp [ipv4 unicast] summary
- mode: `exec`
```config
show ip bgp [ipv4 unicast] summary
```

### show ip bgp treat-as-withdraw [< ネットワークアドレス > ]
- mode: `exec`
```config
show ip bgp treat-as-withdraw [< ネットワークアドレス > ]
```

### command_23
- mode: `exec`
```config
show ip bgp treat-as-withdraw ipv4 unicast [< ネットワークアドレス > ]
```

### clear ipv6 bgp redistribute <対象経路> [vrf <VRF 名>]
- mode: `config`
```config
clear ipv6 bgp redistribute <対象経路> [vrf <VRF 名>]
```

### clear ipv6 bgp statistics
- mode: `config`
```config
clear ipv6 bgp statistics
274
```

### show ipv6 bgp [< ネットワークアドレス > [longer-prefixes]]
- mode: `exec`
```config
show ipv6 bgp [< ネットワークアドレス > [longer-prefixes]]
```

### command_27
- mode: `exec`
```config
show ipv6 bgp community [{< コミュニティ >|< コミュニティ > [exact-match]}]
```

### command_28
- mode: `exec`
```config
show ipv6 bgp community-list {< コミュニティリスト番号>|< コミュニティリスト名>} [exact-match]
```

### show ipv6 bgp dampened-paths
- mode: `exec`
```config
show ipv6 bgp dampened-paths
```

### show ipv6 bgp filter-list <AS-PATH リスト名>
- mode: `exec`
```config
show ipv6 bgp filter-list <AS-PATH リスト名>
```

### show ipv6 bgp flap-statistics
- mode: `exec`
```config
show ipv6 bgp flap-statistics
```

### show ipv6 bgp neighbors <BGP ピア > <対象経路>
- mode: `exec`
```config
show ipv6 bgp neighbors <BGP ピア > <対象経路>
```

### show ipv6 bgp prefix-list < プレフィックス名 >
- mode: `exec`
```config
show ipv6 bgp prefix-list < プレフィックス名 >
```

### show ipv6 bgp regexp <正規表現>
- mode: `exec`
```config
show ipv6 bgp regexp <正規表現>
284
```

### show ipv6 bgp summary
- mode: `exec`
```config
show ipv6 bgp summary
```

### show ipv6 bgp treat-as-withdraw [< ネットワークアドレス >]
- mode: `exec`
```config
show ipv6 bgp treat-as-withdraw [< ネットワークアドレス >]
```

### command_37
- mode: `exec`
```config
show ip bgp vpnv4 {all | rd <RD値 > | vrf <VRF名>} [{detail | < ネットワークアドレス > | tags}]
```

### command_38
- mode: `exec`
```config
show ip bgp vpnv4 {all | rd <RD値 > | vrf <VRF名>} neighbors [<BGP ピア >] [<対象経路 >]
```

### command_39
- mode: `exec`
```config
show ip bgp vpnv4 {all | rd <RD値 > | vrf [<VRF名 >]} summary
```

### command_40
- mode: `exec`
```config
show ip bgp treat-as-withdraw vpnv4 {all | rd <RD値> | vrf <VRF名>} < ネットワークアドレス >
```

### command_41
- mode: `exec`
```config
show ip bgp vpnv6 {all | rd <RD値 > | vrf <VRF名>} [{detail | < ネットワークアドレス > | tags}]
```

### command_42
- mode: `exec`
```config
show ip bgp vpnv6 {all | rd <RD値 > | vrf <VRF名>} neighbors [<BGP ピア >] [<対象経路 >]
300
```

### command_43
- mode: `exec`
```config
show ip bgp vpnv6 {all | rd <RD値 > | vrf [<VRF名 >]} summary
```

### command_44
- mode: `exec`
```config
show ip bgp treat-as-withdraw vpnv6 {all | rd <RD値> | vrf <VRF名>} < ネットワークアドレス >
```

