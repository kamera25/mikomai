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
- show
parameters:
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# Furukawa Fitelnet Border Gateway Protocol (BGP) (cmd refe ope)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 71, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`

## コマンドテンプレート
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

### command_3
- mode: `config-router`
```config
BGP table version is 3, local router ID is xxx.xxx.xxx.xxx
```

### command_4
- mode: `exec`
```config
show ip bgp community [< コミュニティ >] [< コミュニティ >] [exact-match]
```

### show ip bgp community-info
- mode: `exec`
```config
show ip bgp community-info
```

### command_6
- mode: `exec`
```config
show ip bgp community-list {< コミュニティリスト番号>|<コミュニティリスト名>} [exact-match]
```

### show ip bgp ipv4 unicast community-list
- mode: `exec`
```config
show ip bgp ipv4 unicast community-list
```

### show ip bgp dampening parameters
- mode: `exec`
```config
show ip bgp dampening parameters
```

### bgp dampening 1 750 2000 4
- mode: `config`
```config
bgp dampening 1 750 2000 4
```

### No BGP process is configured
- mode: `config`
```config
No BGP process is configured
```

### show ip bgp dampened-paths
- mode: `exec`
```config
show ip bgp dampened-paths
```

### command_12
- mode: `config-router`
```config
BGP table version is 0, local router ID is xxx.xxx.xxx.xxx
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

### show ip bgp ipv4 unicast
- mode: `exec`
```config
show ip bgp ipv4 unicast
```

### command_16
- mode: `exec`
```config
show ip bgp ipv4 unicast [< ネットワークアドレス > [longer-prefixes]]
```

### command_17
- mode: `config-router`
```config
BGP table version is 476992, local router ID is xxx.xxx.xxx.xxx
```

### BGP routing table entry for {{ip_address}}/24
- mode: `config`
```config
BGP routing table entry for {{ip_address}}/24
```

### BGP table version is
- mode: `config`
```config
BGP table version is
```

### BGP routing table entry for
- mode: `config`
```config
BGP routing table entry for
```

### show ip bgp [< ネットワークアドレス > [longer-prefixes]]
- mode: `exec`
```config
show ip bgp [< ネットワークアドレス > [longer-prefixes]]
```

### command_22
- mode: `exec`
```config
show ip bgp [ipv4 unicast] neighbors [<BGP ピア >] [<対象経路 >]
```

### command_23
- mode: `config-router`
```config
BGP neighbor is xxx.xxx.xxx.xxx, remote AS 64497, local AS 64496, internal link
BGP version 4, remote router ID xxx.xxx.xxx.xxx
BGP state = Established, up for 00:09:41
```

### BGP connection: non shared network
- mode: `config`
```config
BGP connection: non shared network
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

### BGP scan is not support
- mode: `config`
```config
BGP scan is not support
```

### BGP instance : AS is 64496,DEFAULT
- mode: `config`
```config
BGP instance : AS is 64496,DEFAULT
```

### BGP connected route:
- mode: `config`
```config
BGP connected route:
```

### BGP instance : AS is 64497,DEFAULT
- mode: `config`
```config
BGP instance : AS is 64497,DEFAULT
```

### show ip bgp [ipv4 unicast] summary
- mode: `exec`
```config
show ip bgp [ipv4 unicast] summary
```

### command_34
- mode: `config-router`
```config
BGP router identifier xxx.xxx.xxx.xxx, local AS number 64496
```

### BGP peer-group Group listen range group members:
- mode: `config`
```config
BGP peer-group Group listen range group members:
```

### show ip bgp treat-as-withdraw [< ネットワークアドレス > ]
- mode: `exec`
```config
show ip bgp treat-as-withdraw [< ネットワークアドレス > ]
```

### command_37
- mode: `config-router`
```config
BGP Treat-as-withdraw table version is 2, local router ID is xxx.xxx.xxx.xxx
```

### command_38
- mode: `config`
```config
BGP Treat-as-withdraw table entry for {{ip_address}}/24
```

### BGP Treat-as-withdraw table version is
- mode: `config`
```config
BGP Treat-as-withdraw table version is
```

### BGP Treat-as-withdraw table entry for
- mode: `config`
```config
BGP Treat-as-withdraw table entry for
```

### show ip bgp treat-as-withdraw ipv4 unicast
- mode: `exec`
```config
show ip bgp treat-as-withdraw ipv4 unicast
```

### command_42
- mode: `exec`
```config
show ip bgp treat-as-withdraw ipv4 unicast [< ネットワークアドレス > ]
```

### show ipv6 bgp [< ネットワークアドレス > [longer-prefixes]]
- mode: `exec`
```config
show ipv6 bgp [< ネットワークアドレス > [longer-prefixes]]
```

### command_44
- mode: `config-router`
```config
BGP table version is x, local router ID is xxx.xxx.xxx.xxx
```

### BGP routing table entry for 2001:db8::/32
- mode: `config`
```config
BGP routing table entry for 2001:db8::/32
```

### command_46
- mode: `exec`
```config
show ipv6 bgp community [{< コミュニティ >|< コミュニティ > [exact-match]}]
```

### command_47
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
```

### show ipv6 bgp summary
- mode: `exec`
```config
show ipv6 bgp summary
```

### command_55
- mode: `config-router`
```config
BGP router identifier xxx.xxx.xxx.xxx, local AS number 65000
```

### show ipv6 bgp treat-as-withdraw [< ネットワークアドレス >]
- mode: `exec`
```config
show ipv6 bgp treat-as-withdraw [< ネットワークアドレス >]
```

### command_57
- mode: `config`
```config
BGP Treat-as-withdraw table entry for 2001:db8::/32
```

### command_58
- mode: `exec`
```config
show ip bgp vpnv4 {all | rd <RD値 > | vrf <VRF名>} [{detail | < ネットワークアドレス > | tags}]
```

### command_59
- mode: `exec`
```config
show ip bgp vpnv4 {all | rd <RD値 > | vrf <VRF名>} neighbors [<BGP ピア >] [<対象経路 >]
```

### command_60
- mode: `config-router`
```config
BGP neighbor is xxx.xxx.xxx.xxx, vrf VRF-A, remote AS 64497, local AS 64496, internal link
BGP version 4, remote router ID xxx.xxx.xxx.xxx
BGP state = Established, up for 00:01:18
```

### show ip bgp vpnv4 summary
- mode: `exec`
```config
show ip bgp vpnv4 summary
```

### command_62
- mode: `exec`
```config
show ip bgp vpnv4 {all | rd <RD値 > | vrf [<VRF名 >]} summary
```

### command_63
- mode: `exec`
```config
show ip bgp treat-as-withdraw vpnv4 {all | rd <RD値> | vrf <VRF名>} < ネットワークアドレス >
```

### command_64
- mode: `exec`
```config
show ip bgp vpnv6 {all | rd <RD値 > | vrf <VRF名>} [{detail | < ネットワークアドレス > | tags}]
```

### show ip bgp vpnv6 neighbors
- mode: `exec`
```config
show ip bgp vpnv6 neighbors
```

### command_66
- mode: `exec`
```config
show ip bgp vpnv6 {all | rd <RD値 > | vrf <VRF名>} neighbors [<BGP ピア >] [<対象経路 >]
```

### command_67
- mode: `config-router`
```config
BGP neighbor is xxxx:x::x, remote AS 64497, local AS 64496, internal link
BGP version 4, remote router ID xxx.xxx.xxx.xxx
BGP state = Established, up for 00:01:18
```

### show ip bgp vpnv6 summary
- mode: `exec`
```config
show ip bgp vpnv6 summary
```

### command_69
- mode: `exec`
```config
show ip bgp vpnv6 {all | rd <RD値 > | vrf [<VRF名 >]} summary
```

### command_70
- mode: `exec`
```config
show ip bgp treat-as-withdraw vpnv6 {all | rd <RD値> | vrf <VRF名>} < ネットワークアドレス >
```

### command_71
- mode: `config`
```config
BGP Treat-as-withdraw table entry for 2001:db8::1/32
```

