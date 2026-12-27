---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- interfaces
- furukawa_fitelnet
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- furukawa
- fitelnet
- addressing
- cmd
- refe
- ope
- clear
- offline
- online
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# Furukawa Fitelnet Interfaces & IP Addressing (cmd refe ope)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### clear interface < インタフェース名 > [< インタフェース番号>]
- mode: `config-if`
```config
clear interface < インタフェース名 > [< インタフェース番号>]
```

### clear ip fragments statistics
- mode: `config`
```config
clear ip fragments statistics
```

### offline < インタフェース名> {< インタフェース番号> | all}
- mode: `config`
```config
offline < インタフェース名> {< インタフェース番号> | all}
exec shutdown < インタフェース名> {< インタフェース番号 > | all} [moff]
```

### online < インタフェース名> {< インタフェース番号> | all}
- mode: `config`
```config
online < インタフェース名> {< インタフェース番号> | all}
exec no-shutdown < インタフェース名 > {< インタフェース番号> | all} [moff]
```

### show interface description
- mode: `exec`
```config
show interface description
```

### command_6
- mode: `exec`
```config
show interface gigaethernet [<インタフェース番号>[.<サブインタフェースインデックス番号>]] [extended-statistics]
```

### command_7
- mode: `exec`
```config
show interface port-channel [< インタフェース番号>] [detail]
157
```

### show interface port-channel survey
- mode: `exec`
```config
show interface port-channel survey
```

### show interface loopback [< インタフェース番号 >]
- mode: `exec`
```config
show interface loopback [< インタフェース番号 >]
```

### show interface null [0]
- mode: `exec`
```config
show interface null [0]
```

### show interface tunnel [< インタフェース番号>] [detail]
- mode: `exec`
```config
show interface tunnel [< インタフェース番号>] [detail]
```

### show interface tunnel survey
- mode: `exec`
```config
show interface tunnel survey
169
```

### command_13
- mode: `exec`
```config
show interface lte-module [< インタフェース番号>] [verbose]
```

### statistics]
- mode: `config-if`
```config
statistics]
show interface trunk-channel [< インタフェース番号 >[.< サブインタフェースインデックス番号 >]] [extended-
```

### show interface usb-ethernet [< インタフェース番号>]
- mode: `exec`
```config
show interface usb-ethernet [< インタフェース番号>]
```

### show ip fragments statistics
- mode: `exec`
```config
show ip fragments statistics
```

### show vlan-id-any status
- mode: `exec`
```config
show vlan-id-any status
```

### show tag-map [summary | tunnel < インタフェース番号> ]
- mode: `exec`
```config
show tag-map [summary | tunnel < インタフェース番号> ]
```

### pppoe connect tunnel < インタフェース番号> [moff]
- mode: `config`
```config
pppoe connect tunnel < インタフェース番号> [moff]
```

### pppoe disconnect tunnel < インタフェース番号> [moff]
- mode: `config`
```config
pppoe disconnect tunnel < インタフェース番号> [moff]
183
```

### show pppoe session [tunnel < インタフェース番号>]
- mode: `exec`
```config
show pppoe session [tunnel < インタフェース番号>]
```

### show pppoe session summary
- mode: `exec`
```config
show pppoe session summary
```

### command_23
- mode: `config`
```config
clear ip arp-cache [vrf [<VRF名 >]] [<IPv4 アドレス >]
```

### command_24
- mode: `config`
```config
clear ip dhcp client lease < インタフェース名 > < インタフェース番号> [moff]
```

### command_25
- mode: `config`
```config
clear ip dhcp {client | server | relay} statistics [< インタフェース名> [< インタフェース番号>]]
346
```

### command_26
- mode: `config`
```config
clear ip dhcp server decline < インタフェース名 > < インタフェース番号> [moff]
```

### command_27
- mode: `config`
```config
dhcp server [< インタフェース名> [< インタフェース番号>]] {enable|disable} [moff]
```

### command_28
- mode: `config`
```config
dhcp relay [< インタフェース名> [< インタフェース番号 >]] {enable|disable} [moff]
```

### command_29
- mode: `config`
```config
clear ip prefix-list [< プロトコル名>] [< プレフィックスリスト名 > [< プレフィックス >]]
```

### command_30
- mode: `config`
```config
clear ip route [vrf <VRF名 >] {* | <IPv4 アドレス > [< ネットマスク >]}
```

### clear ip traffic
- mode: `config`
```config
clear ip traffic
```

### command_32
- mode: `config`
```config
renew ip dhcp client lease < インタフェース名 > < インタフェース番号> [moff]
```

### cache | static]
- mode: `config`
```config
cache | static]
show ip arp [vrf <VRF名>] [< インタフェース名> < インタフェース番号 >] [<IPv4 アドレス > | <MACアドレス > |
```

### command_34
- mode: `exec`
```config
show ip community-list [{< コミュニティリスト番号 > | < コミュニティリスト名 >}]
```

### command_35
- mode: `exec`
```config
show ip extcommunity-list [{<拡張コミュニティリスト番号>|< 拡張コミュニティリスト名 >}]
```

### show ip icmp status [vrf <VRF名 > | all]
- mode: `exec`
```config
show ip icmp status [vrf <VRF名 > | all]
```

### show ip interface brief
- mode: `exec`
```config
show ip interface brief
```

### command_38
- mode: `exec`
```config
show ip interface gigaethernet [< インタフェース番号 >[.< サブインタフェースインデックス番号>]]
361
```

### show ip interface port-channel [< インタフェース番号>]
- mode: `exec`
```config
show ip interface port-channel [< インタフェース番号>]
362
```

### show ip interface loopback [< インタフェース番号>]
- mode: `exec`
```config
show ip interface loopback [< インタフェース番号>]
```

### show ip interface null [0]
- mode: `exec`
```config
show ip interface null [0]
```

### show ip interface tunnel [< インタフェース番号 >]
- mode: `exec`
```config
show ip interface tunnel [< インタフェース番号 >]
365
```

### show ip interface lte-module [< インタフェース番号>]
- mode: `exec`
```config
show ip interface lte-module [< インタフェース番号>]
366
```

### command_44
- mode: `exec`
```config
show ip interface trunk-channel [< インタフェース番号 >[.< サブインタフェースインデックス番号>]]
367
```

### show ip local pool [< アドレスプール名>]
- mode: `exec`
```config
show ip local pool [< アドレスプール名>]
```

### command_46
- mode: `exec`
```config
show ip prefix-list [< プロトコル名 >] [< プレフィックスリスト名> [< プレフィックス > [first-match | longer] | seq <
```

### command_47
- mode: `exec`
```config
show ip prefix-list [< プロトコル名>] detail [< プレフィックスリスト名>]
```

### command_48
- mode: `exec`
```config
show ip prefix-list [< プロトコル名 >] summary [< プレフィックスリスト名>]
```

### command_49
- mode: `exec`
```config
show ip protocols [rip | ospf [all | < プロセス番号 >] | bgp]
```

### command_50
- mode: `exec`
```config
show ip route [vrf {<VRF名> | *}] [{< 宛先アドレス > | < プロトコル名> | summary | statistics | tag < タグ値 >}]
```

### show ip traffic
- mode: `exec`
```config
show ip traffic
```

### command_52
- mode: `exec`
```config
show ip dhcp {client | server | relay} statistics [< インタフェース名> [< インタフェース番号 >]]
```

### command_53
- mode: `exec`
```config
show ip dhcp client lease[< インタフェース名>[< インタフェース番号 >]]
392
```

### command_54
- mode: `exec`
```config
show ip dhcp server lease [< インタフェース名> [< インタフェース番号>]]
```

### show nsm dhcp gw data
- mode: `exec`
```config
show nsm dhcp gw data
```

### command_56
- mode: `config`
```config
clear ipv6 dhcp client binding < インタフェース名> < インタフェース番号 > [moff]
```

### command_57
- mode: `config`
```config
clear ipv6 dhcp {client | relay | server} statistics [{< インタフェース名 > [< インタフェース番号>] | all}]
```

### command_58
- mode: `config`
```config
clear ipv6 dhcp server binding < インタフェース名 > < インタフェース番号> [moff]
```

### command_59
- mode: `config`
```config
clear ipv6 neighbors [vrf [<VRF名>]] [<IPv6 アドレス >]
```

### command_60
- mode: `config`
```config
clear ipv6 prefix-list [< プロトコル名 >] [< プレフィックスリスト名 > [< プレフィックス >]]
```

### command_61
- mode: `config`
```config
clear ipv6 route [vrf <VRF名>]{* | <IPv6 アドレス >/< プレフィックス長 >}
```

### clear ipv6 traffic
- mode: `config`
```config
clear ipv6 traffic
```

### command_63
- mode: `config`
```config
renew ipv6 dhcp client binding < インタフェース名> < インタフェース番号 > [moff]
```

### command_64
- mode: `exec`
```config
show ipv6 dhcp client binding[< インタフェース名>[< インタフェース番号>]]
```

### command_65
- mode: `exec`
```config
show ipv6 dhcp {client | server | relay} statistics [{< インタフェース名> [< インタフェース番号> ] | all}]
406
```

### command_66
- mode: `exec`
```config
show ipv6 dhcp server binding [< インタフェース名 >[< インタフェース番号>]]
```

### show ipv6 icmp status [vrf <VRF名> | all]
- mode: `exec`
```config
show ipv6 icmp status [vrf <VRF名> | all]
```

### show ipv6 interface brief [all]
- mode: `exec`
```config
show ipv6 interface brief [all]
```

### command_69
- mode: `exec`
```config
show ipv6 interface gigaethernet [< インタフェース番号>[.< サブインタフェースインデックス番号 >]]
```

### show ipv6 interface port-channel [< インタフェース番号>]
- mode: `exec`
```config
show ipv6 interface port-channel [< インタフェース番号>]
```

### show ipv6 interface loopback [< インタフェース番号 >]
- mode: `exec`
```config
show ipv6 interface loopback [< インタフェース番号 >]
```

### show ipv6 interface tunnel [< インタフェース番号>]
- mode: `exec`
```config
show ipv6 interface tunnel [< インタフェース番号>]
```

### show ipv6 interface lte-module [< インタフェース番号>]
- mode: `exec`
```config
show ipv6 interface lte-module [< インタフェース番号>]
```

### command_74
- mode: `exec`
```config
show ipv6 interface trunk-channel [< インタフェース番号>[.< サブインタフェースインデックス番号>]]
```

### show ipv6 local pool [< アドレスプール名>]
- mode: `exec`
```config
show ipv6 local pool [< アドレスプール名>]
```

### command_76
- mode: `exec`
```config
show ipv6 neighbors [vrf <VRF名 >] [< インタフェース名 > < インタフェース番号> | <IPv6アドレス>]
```

### command_77
- mode: `exec`
```config
show ipv6 prefix-list [ プロトコル名] detail [< プレフィックスリスト名>]
```

### command_78
- mode: `exec`
```config
show ipv6 prefix-list [ プロトコル名] summary [< プレフィックスリスト名>]
```

### command_79
- mode: `exec`
```config
show ipv6 route [vrf {<VRF名 > | *}] [{<宛先アドレス > | < プロトコル名> || summary | statistics | tag < タグ値>}]
```

### command_80
- mode: `exec`
```config
show ipv6 routers [interface < インタフェース名> < インタフェース番号 >]
```

