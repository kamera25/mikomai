---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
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
- config
parameters:
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: subnet_mask
  type: ipv4_mask
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# Furukawa Fitelnet Interfaces & IP Addressing (cmd refe config)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `subnet_mask`: type=ipv4_mask, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### command_1
- mode: `config-if`
```config
interface gigaethernet < インタフェース番号 >[.< サブインタフェースインデックス番号>]
no interface gigaethernet < インタフェース番号>[.< サブインタフェースインデックス番号>]
```

### interface loopback < インタフェース番号>
- mode: `config-if`
```config
interface loopback < インタフェース番号>
no interface loopback < インタフェース番号 >
```

### interface port-channel < インタフェース番号 >
- mode: `config-if`
```config
interface port-channel < インタフェース番号 >
no interface port-channel < インタフェース番号>
```

### interface tunnel < インタフェース番号 >
- mode: `config-if`
```config
interface tunnel < インタフェース番号 >
no interface tunnel < インタフェース番号>
```

### interface lte-module < インタフェース番号 >
- mode: `config-if`
```config
interface lte-module < インタフェース番号 >
no interface lte-module < インタフェース番号>
```

### command_6
- mode: `config-if`
```config
interface trunk-channel < インタフェース番号>[.< サブインタフェースインデックス番号 >]
no interface trunk-channel < インタフェース番号>[.< サブインタフェースインデックス番号>]
```

### interface usb-ethernet < インタフェース番号 >
- mode: `config-if`
```config
interface usb-ethernet < インタフェース番号 >
no interface usb-ethernet < インタフェース番号>
```

### interface < インタフェース名> < インタフェース番号 >
- mode: `config-if`
```config
interface < インタフェース名> < インタフェース番号 >
```

### interface GigaEthernet 1/1
- mode: `config-if`
```config
interface GigaEthernet 1/1
vlan-id 1 bridge-group 1
channel-group 1
```

### interface GigaEthernet 1/2
- mode: `config-if`
```config
interface GigaEthernet 1/2
vlan-id 1 bridge-group 2
channel-group 2
```

### vlan-id 1
- mode: `config`
```config
vlan-id 1
```

### channel-group 1
- mode: `config`
```config
channel-group 1
```

### interface GigaEthernet 2/1 vlan-id 1
- mode: `config-if`
```config
interface GigaEthernet 2/1 vlan-id 1
```

### channel-group 2
- mode: `config`
```config
channel-group 2
```

### channel-group 1 exit
- mode: `config`
```config
channel-group 1 exit
```

### channel-group <port-channel インタフェース番号 >
- mode: `config`
```config
channel-group <port-channel インタフェース番号 >
no channel-group [<port-channel インタフェース番号 >]
```

### description <説明 >
- mode: `config`
```config
description <説明 >
```

### mtu <MTU長>
- mode: `config`
```config
mtu <MTU長>
```

### shutdown
- mode: `config`
```config
shutdown
no shutdown
```

### command_20
- mode: `config`
```config
tunnel mode {ipsec [map <VPN セレクタ名 >] [match address <IPSEC セレクタ名>] | ipinip tunnel-profile <IPinIP プロ
```

### command_21
- mode: `config`
```config
no tunnel mode [ipsec [map <VPN セレクタ名 > [match address <IPSEC セレクタ名 >]] | ipinip tunnel-profile <IPinIP プ
```

### vlan-id {<VLAN-ID値 > | any}
- mode: `config`
```config
vlan-id {<VLAN-ID値 > | any}
no vlan-id [<VLAN-ID値 > | any]
```

### interface GigaEthernet 2/1
- mode: `config-if`
```config
interface GigaEthernet 2/1
vlan-id 1 bridge-group 2
```

### interface GigaEthernet １/2
- mode: `config-if`
```config
interface GigaEthernet １/2
vlan-id 2
```

### vlan-id any <vlan-id-range> [<vlan-id-range> ..]
- mode: `config`
```config
vlan-id any <vlan-id-range> [<vlan-id-range> ..]
no vlan-id any [<vlan-id-range> ..]
```

### command_26
- mode: `config`
```config
switchport passthrough < インタフェース名> < インタフェース番号 >[.< サブインタフェースインデックス番号>]
no switchport passthrough [<インタフェース名> <インタフェース番号>[.<サブインタフェースインデックス番号>]]
```

### switchport transparent
- mode: `config`
```config
switchport transparent
no switchport transparent
```

### command_28
- mode: `config`
```config
ip route < ネットワークアドレス > < ネットマスク > <Next-hop> [event-track < トラック名 >] [<ディスタンス値>]
```

### command_29
- mode: `config`
```config
no ip route < ネットワークアドレス > < ネットマスク > <Next-hop> [event-track < トラック名>] [<ディスタンス値
```

### command_30
- mode: `config`
```config
ip route <ネットワークアドレス > <ネットマスク > < インタフェース名> < インタフェース番号> [event-track <
```

### command_31
- mode: `config`
```config
no ip route < ネットワークアドレス > < ネットマスク > < インタフェース名 > < インタフェース番号 > [event-track
```

### command_32
- mode: `config`
```config
ip route < ネットワークアドレス > < ネットマスク > dhcp <DHCP クライアントインタフェース名> <DHCP クライ
```

### command_33
- mode: `config`
```config
no ip route < ネットワークアドレス > < ネットマスク > dhcp <DHCP クライアントインタフェース名 > <DHCP クラ
```

### command_34
- mode: `config`
```config
ip address { [ <IPv4 アドレス > < ネットマスク > | autoconfig-map-46pp <IPinIP プロファイル名 > ] | secondary <IPv4
```

### command_35
- mode: `config`
```config
no ip address { [ <IPv4 アドレス > < ネットマスク > | autoconfig-map-46pp <IPinIP プロファイル名> ] | secondary <IPv4
```

### interface Port-channel 1
- mode: `config-if`
```config
interface Port-channel 1
ip address {{ip_address}} {{subnet_mask}} exit
```

### interface Port-channel 2
- mode: `config-if`
```config
interface Port-channel 2
ip address {{ip_address}} {{subnet_mask}} exit
```

### ip proxy-arp
- mode: `config`
```config
ip proxy-arp
no ip proxy-arp
```

### command_39
- mode: `config`
```config
dns < プライマリ DNS サーバアドレス > [< セカンダリ DNS サーバアドレス >]
no dns [< プライマリ DNS サーバアドレス > [< セカンダリ DNS サーバアドレス >]]
```

### logging lease enable
- mode: `config`
```config
logging lease enable
no logging lease enable
```

### command_41
- mode: `config`
```config
ipv6 prefix-list < プレフィックスリスト名> seq < シーケンス番号> {permit | deny} {< プレフィックス > [ge <1-128>]
```

### command_42
- mode: `config`
```config
no ipv6 prefix-list <プレフィックスリスト名> [seq <シーケンス番号> {permit | deny} {< プレフィックス > [ge <1-
```

### command_43
- mode: `config`
```config
ipv6 prefix-list < プレフィックスリスト名 > description <名称>
no ipv6 prefix-list < プレフィックスリスト名> description [< 名称 >]
```

### command_44
- mode: `config`
```config
ipv6 route < ネットワークアドレス >/< プレフィックス長> <Next-hop> [event-track < トラック名>] [<ディスタン
```

### command_45
- mode: `config`
```config
no ipv6 route < ネットワークアドレス >/< プレフィックス長> <Next-hop> [event-track < トラック名>] [<ディスタ
```

### command_46
- mode: `config`
```config
ipv6 route <ネットワークアドレス >/<プレフィックス長> < インタフェース名> < インタフェース番号> [< リン
```

### command_47
- mode: `config`
```config
no ipv6 route < ネットワークアドレス >/< プレフィックス長 > < インタフェース名> < インタフェース番号> [< リ
```

### command_48
- mode: `config`
```config
ipv6 route < ネットワークアドレス >/< プレフィックス長> dhcp <DHCP クライアントインタフェース名 > <DHCP
```

### command_49
- mode: `config`
```config
no ipv6 route <ネットワークアドレス>/<プレフィックス長> dhcp <DHCP クライアントインタフェース名> <DHCP
```

### command_50
- mode: `config`
```config
ipv6 address {{<IPv6 アドレス >/< プレフィックス長 > [{eui-64 | anycast}] | <IPv6 アドレス > link-local} | autoconfig
```

### command_51
- mode: `config`
```config
no ipv6 address {<IPv6 アドレス >[/< プレフィックス長 > [{eui-64 | anycast}]] | autoconfig [interface-id < インタフェー
```

### command_52
- mode: `config`
```config
ipv6 address dhcp <DHCP クライアントインタフェース名 > <DHCP クライアントインタフェース番号 > < インタ
```

### command_53
- mode: `config`
```config
no ipv6 address dhcp [<DHCP クライアントインタフェース名> <DHCP クライアントインタフェース番号> < イン
```

### command_54
- mode: `config`
```config
ipv6 dhcp service { client [ auto [ request-ra-change ] ] | server | relay ｛<DHCPv6 サーバアドレス > | dest <送信先イ
```

### command_55
- mode: `config`
```config
no ipv6 dhcp service [ client [ auto [ request-ra-change ] ] | server | relay ｛<DHCPv6 サーバアドレス > | dest < 送信先
```

### ipv6 dhcp client-profile <client プロファイル名 >
- mode: `config`
```config
ipv6 dhcp client-profile <client プロファイル名 >
no ipv6 dhcp client-profile <client プロファイル名>
```

### ipv6 dhcp relay-profile <relay プロファイル名>
- mode: `config`
```config
ipv6 dhcp relay-profile <relay プロファイル名>
no ipv6 dhcp relay-profile <relay プロファイル名>
```

### ipv6 dhcp server-profile <server プロファイル名 >
- mode: `config`
```config
ipv6 dhcp server-profile <server プロファイル名 >
no ipv6 dhcp server-profile <server プロファイル名>
```

### ipv6 dhcp host-database
- mode: `config`
```config
ipv6 dhcp host-database
no ipv6 dhcp host-database
```

### command_60
- mode: `config`
```config
dns {<プライマリ DNSサーバアドレス > [< セカンダリ DNS サーバアドレス >] | <DHCP クライアントインタフェー
```

### command_61
- mode: `config`
```config
no dns [{< プライマリ DNS サーバアドレス > [< セカンダリ DNS サーバアドレス >] | <DHCP クライアントインタ
```

### logging send-recv enable
- mode: `config`
```config
logging send-recv enable
no logging send-recv enable
```

### command_63
- mode: `config`
```config
ipv6 nd dns-server <X::X> {<lifetime> | infinity | ra < インタフェース名> < インタフェース番号>}
no ipv6 nd dns-server <X::X> [<lifetime> | infinity | ra < インタフェース名> < インタフェース番号>]
```

### command_64
- mode: `config`
```config
ipv6 nd dns-search-list < サーバドメイン名> {<lifetime> | infinity}
no ipv6 nd dns-search-list < サーバドメイン名 > [<lifetime> | infinity]
```

### ipv6 nd max-solicit <NS最大送信回数>
- mode: `config`
```config
ipv6 nd max-solicit <NS最大送信回数>
no ipv6 nd max-solicit [<NS最大送信回数>]
```

### ipv6 nd packet-hold <装置最大数> <1 エントリ最大数 >
- mode: `config`
```config
ipv6 nd packet-hold <装置最大数> <1 エントリ最大数 >
no ipv6 nd packet-hold [<装置最大数 > <1 エントリ最大数>]
```

### command_67
- mode: `config`
```config
ipv6 nd logging {send-dad | send-rs | receive-ra }
no ipv6 nd logging {send-dad | send-rs | receive-ra}
```

### ipv6 nd managed-config-flag
- mode: `config`
```config
ipv6 nd managed-config-flag
no ipv6 nd managed-config-flag
```

### ipv6 nd ns-interval <NS送信間隔>
- mode: `config`
```config
ipv6 nd ns-interval <NS送信間隔>
no ipv6 nd ns-interval [<NS送信間隔>]
```

### ipv6 nd other-config-flag
- mode: `config`
```config
ipv6 nd other-config-flag
no ipv6 nd other-config-flag
```

### command_71
- mode: `config`
```config
ipv6 nd prefix-advertisement < プレフィックス > <Valid Lifetime> <Preferred Lifetime> [onlink] [autoconfig]
no ipv6 nd prefix-advertisement < プレフィックス > [<Valid Lifetime> <Preferred Lifetime> [onlink] [autoconfig]]
```

### ipv6 nd pre-solution disable
- mode: `config`
```config
ipv6 nd pre-solution disable
no ipv6 nd pre-solution disable
```

### ipv6 nd ra-delay <RS初回送信遅延時間 >
- mode: `config`
```config
ipv6 nd ra-delay <RS初回送信遅延時間 >
no ipv6 nd ra-delay [<RS初回送信遅延時間 >]
```

### ipv6 nd ra-interval <RA送信間隔 >
- mode: `config`
```config
ipv6 nd ra-interval <RA送信間隔 >
no ipv6 nd ra-interval [<RA送信間隔 >]
```

### ipv6 nd ra-lifetime < ルータ有効時間>
- mode: `config`
```config
ipv6 nd ra-lifetime < ルータ有効時間>
no ipv6 nd ra-lifetime [< ルータ有効時間>]
```

### ipv6 nd reachable-time <Reachable Time値>
- mode: `config`
```config
ipv6 nd reachable-time <Reachable Time値>
no ipv6 nd reachable-time [<Reachable Time値>]
```

### command_77
- mode: `config`
```config
ipv6 nd receive-ra [prefix-delegation < インタフェース名> < インタフェース番号>]
no ipv6 nd receive-ra [prefix-delegation < インタフェース名> < インタフェース番号 >]
```

### ipv6 nd receive-ra overwrite
- mode: `config`
```config
ipv6 nd receive-ra overwrite
no ipv6 nd receive-ra overwrite
```

### command_79
- mode: `config`
```config
ipv6 nd rs-delay <RS初回送信遅延時間 > {<RS送信間隔> | backoff [<RS 最大送信間隔>]}
no ipv6 nd rs-delay [<RS初回送信遅延時間> {<RS 送信間隔> | backoff [<RS最大送信間隔>]}]
```

### ipv6 nd rs-times <RS送信回数 >
- mode: `config`
```config
ipv6 nd rs-times <RS送信回数 >
no ipv6 nd rs-times [<RS送信回数 >]
```

