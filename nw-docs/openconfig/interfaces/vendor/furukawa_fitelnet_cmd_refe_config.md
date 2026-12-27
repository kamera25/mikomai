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

### mac-address-table aging-time < エージアウト時間>
- mode: `config`
```config
mac-address-table aging-time < エージアウト時間>
no mac-address-table aging-time [< エージアウト時間 >]
```

### mac-address-table lan aging-time < エージアウト時間>
- mode: `config`
```config
mac-address-table lan aging-time < エージアウト時間>
no mac-address-table lan aging-time [< エージアウト時間>]
```

### command_10
- mode: `config`
```config
mac-address-table total-max-entry < 最大学習エントリ数 > [threshold < 警告エントリ数 >]
no mac-address-table total-max-entry [< 最大学習エントリ数 > [threshold [< 警告エントリ数 >]]]
134
```

### command_11
- mode: `config-if`
```config
mac-address-table static <MAC アドレス > [c-vlan < カスタマ VLAN-ID>] bridge-group < ブリッジグループ番号 >
interface < インタフェース名> < インタフェース番号 >
no mac-address-table static <MAC アドレス > [c-vlan < カスタマ VLAN-ID>] bridge-group < ブリッジグループ番号>
```

### bridge-group < ブリッジグループ番号> [client | server]
- mode: `config`
```config
bridge-group < ブリッジグループ番号> [client | server]
no bridge-group [< ブリッジグループ番号 > [client | server]]
```

### channel-group <port-channel インタフェース番号 >
- mode: `config`
```config
channel-group <port-channel インタフェース番号 >
no channel-group [<port-channel インタフェース番号 >]
```

### trunk-group <trunk-channel インタフェース番号>
- mode: `config`
```config
trunk-group <trunk-channel インタフェース番号>
no trunk-group [<trunk-channel インタフェース番号>]
```

### description <説明 >
- mode: `config`
```config
description <説明 >
no description
```

### ip fragment-cache disable
- mode: `config`
```config
ip fragment-cache disable
no ip fragment-cache disable
```

### flowcontrol <送信設定 > <受信設定>
- mode: `config`
```config
flowcontrol <送信設定 > <受信設定>
no flowcontrol
```

### load-interval <測定間隔>
- mode: `config`
```config
load-interval <測定間隔>
no load-interval
```

### mac-address <MAC アドレス >
- mode: `config`
```config
mac-address <MAC アドレス >
no mac-address [<MAC アドレス >]
```

### mtu <MTU長>
- mode: `config`
```config
mtu <MTU長>
no mtu
```

### mss <MSS値 >
- mode: `config`
```config
mss <MSS値 >
no mss [<MSS値 >]
```

### service-policy {input | output} <policy-map名>
- mode: `config`
```config
service-policy {input | output} <policy-map名>
no service-policy {input | output} [<policy-map名>]
```

### set mss <MSS値 >
- mode: `config`
```config
set mss <MSS値 >
no set mss [<MSS値>]
```

### link-state always-up
- mode: `config`
```config
link-state always-up
no link-state always-up
```

### shutdown
- mode: `config`
```config
shutdown
no shutdown
```

### ethernet linkdown-delay-time < ガードタイム >
- mode: `config`
```config
ethernet linkdown-delay-time < ガードタイム >
no ethernet linkdown-delay-time [< ガードタイム >]
```

### ethernet linkup-delay-time < ガードタイム >
- mode: `config`
```config
ethernet linkup-delay-time < ガードタイム >
no ethernet linkup-delay-time [< ガードタイム >]
155
```

### speed-duplex {auto | < インタフェース速度 > <duplex>}
- mode: `config`
```config
speed-duplex {auto | < インタフェース速度 > <duplex>}
no speed-duplex [auto |< インタフェース速度 > <duplex>]
```

### mdi <MDI設定>
- mode: `config`
```config
mdi <MDI設定>
no mdi [<MDI設定 >]
```

### command_30
- mode: `config`
```config
tunnel mode {ipsec [map <VPN セレクタ名 >] [match address <IPSEC セレクタ名>] | ipinip tunnel-profile <IPinIP プロ
```

### vlan-id {<VLAN-ID値 > | any}
- mode: `config`
```config
vlan-id {<VLAN-ID値 > | any}
no vlan-id [<VLAN-ID値 > | any]
```

### tagging {transparent|terminate}
- mode: `config`
```config
tagging {transparent|terminate}
no tagging [transparent|terminate]
```

### vlan-id any <vlan-id-range> [<vlan-id-range> ..]
- mode: `config`
```config
vlan-id any <vlan-id-range> [<vlan-id-range> ..]
no vlan-id any [<vlan-id-range> ..]
```

### media <auto | fiber | metal>
- mode: `config`
```config
media <auto | fiber | metal>
no media [<auto | fiber | metal>]
```

### command_35
- mode: `config`
```config
ip redirect dp-forward {enable | disable | discard}
no ip redirect dp-forward [enable | disable | discard]
```

### command_36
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

### tag-map < マップ名 >
- mode: `config`
```config
tag-map < マップ名 >
no tag-map < マップ名>
```

### command_39
- mode: `config`
```config
mapping <tunnel inner vlan-id> ctag <ctag-vlan-id>
no mapping <tunnel inner vlan-id> [ctag <ctag-vlan-id>]
```

### src-ip <IPv4 アドレス > src-mac <MAC アドレス >
- mode: `config`
```config
src-ip <IPv4 アドレス > src-mac <MAC アドレス >
no src-ip <IPv4 アドレス > [src-mac <MAC アドレス >]
```

### command_41
- mode: `config`
```config
account < ユーザ ID> < パスワード > [{secret | private} [encrypted]]
no account [< ユーザ ID> < パスワード > [{secret | private} encrypted]]
```

### authentication accept <認証プロトコル >
- mode: `config`
```config
authentication accept <認証プロトコル >
no authentication accept [<認証プロトコル >]
```

### ncp <NCP>
- mode: `config`
```config
ncp <NCP>
no ncp [<NCP>]
```

### pppoe enable
- mode: `config`
```config
pppoe enable
no pppoe enable
```

### pppoe interface gigaethernet < インタフェース番号 >
- mode: `config-if`
```config
pppoe interface gigaethernet < インタフェース番号 >
no pppoe interface gigaethernet [< インタフェース番号>]
175
```

### pppoe profile <PPPoE プロファイル名>
- mode: `config`
```config
pppoe profile <PPPoE プロファイル名>
no pppoe profile <PPPoE プロファイル名 >
```

### server-name < サーバ名>
- mode: `config`
```config
server-name < サーバ名>
no server-name [< サーバ名>]
```

### service-name < サービス名>
- mode: `config`
```config
service-name < サービス名>
no service-name [< サービス名>]
```

### set mtu <MTU長 >
- mode: `config`
```config
set mtu <MTU長 >
no set mtu [<MTU長 >]
```

### command_50
- mode: `config`
```config
arp <IPv4 アドレス > <MAC アドレス > < インタフェース名> < インタフェース番号 >
no arp <IPv4 アドレス > [<MAC アドレス > < インタフェース名> < インタフェース番号 >]
```

### ip arp packet-hold <装置最大数> <1 エントリ最大数>
- mode: `config`
```config
ip arp packet-hold <装置最大数> <1 エントリ最大数>
no ip arp packet-hold [<装置最大数> <1 エントリ最大数 >]
428
```

### ip arp polling disable
- mode: `config`
```config
ip arp polling disable
no ip arp polling disable
```

### ip arp pre-solution disable
- mode: `config`
```config
ip arp pre-solution disable
no ip arp pre-solution disable
```

### ip arp max-request <ARP リクエスト最大送信回数>
- mode: `config`
```config
ip arp max-request <ARP リクエスト最大送信回数>
no ip arp max-request [<ARP リクエスト最大送信回数>]
```

### ip arp max-neighbors <最大学習ARP数>
- mode: `config`
```config
ip arp max-neighbors <最大学習ARP数>
no ip arp max-neighbors [<最大学習 ARP数 >]
```

### ip arp retry-interval <ARP 再送間隔 >
- mode: `config`
```config
ip arp retry-interval <ARP 再送間隔 >
no ip arp retry-interval [<ARP 再送間隔>]
```

### ip arp timeout <ARP timeout時間>
- mode: `config`
```config
ip arp timeout <ARP timeout時間>
no ip arp timeout [<ARP timeout時間 >]
```

### ip arp suppress-time <ARP送信抑制時間>
- mode: `config`
```config
ip arp suppress-time <ARP送信抑制時間>
no ip arp suppress-time [<ARP送信抑制時間>]
```

### ip domain-name < ドメイン名>
- mode: `config`
```config
ip domain-name < ドメイン名>
no ip domain-name < ドメイン名>
```

### ip host < ホスト名 > <IPv4 アドレス >
- mode: `config`
```config
ip host < ホスト名 > <IPv4 アドレス >
no ip host < ホスト名>
```

### ip icmp disable-sending-errors [<ICMP タイプ >]
- mode: `config`
```config
ip icmp disable-sending-errors [<ICMP タイプ >]
no ip icmp disable-sending-errors [<ICMP タイプ >]
```

### command_62
- mode: `config-if`
```config
ip icmp [vrf <VRF名>] source {interface < インタフェース名> < インタフェース番号 > | address <送信元アドレス >}
no ip icmp [vrf <VRF名>] source [interface < インタフェース名> < インタフェース番号> | address <送信元アドレス >]
436
```

### command_63
- mode: `config`
```config
ip local pool < アドレスプール名 > <割り当て開始アドレス > < 割り当て最終アドレス >
no ip local pool < アドレスプール名> < 割り当て開始アドレス > <割り当て最終アドレス >
```

### command_64
- mode: `config`
```config
ip prefix-list < プレフィックスリスト名> seq < シーケンス番号> {permit | deny} {< プレフィックス > [ge <1-32>] [le
<1-32>] | any}
no ip prefix-list < プレフィックスリスト名> [seq < シーケンス番号 > {permit | deny} {< プレフィックス > [ge <1-32>]
```

### ip prefix-list < プレフィックスリスト名 > description <名称>
- mode: `config`
```config
ip prefix-list < プレフィックスリスト名 > description <名称>
no ip prefix-list < プレフィックスリスト名> description [< 名称>]
```

### command_66
- mode: `config`
```config
ip route < ネットワークアドレス > < ネットマスク > <Next-hop> [event-track < トラック名 >] [<ディスタンス値>]
```

### command_67
- mode: `config`
```config
ip address { [ <IPv4 アドレス > < ネットマスク > | autoconfig-map-46pp <IPinIP プロファイル名 > ] | secondary <IPv4
```

### ip proxy-arp
- mode: `config`
```config
ip proxy-arp
no ip proxy-arp
```

### command_69
- mode: `config`
```config
ip local-proxy-arp {enable | deny <送信元アドレス > < ワイルドカードマスク >}
no ip local-proxy-arp {enable | deny <送信元アドレス > < ワイルドカードマスク >}
```

### ip unnumbered < インタフェース名> < インタフェース番号>
- mode: `config`
```config
ip unnumbered < インタフェース名> < インタフェース番号>
no ip unnumbered
```

### command_71
- mode: `config`
```config
ip dhcp service {client | server | relay < アドレス 1> [< アドレス 2>] [< アドレス 3>] [< アドレス 4>] [source <送信元イ
```

### ip dhcp client-profile <client プロファイル名>
- mode: `config`
```config
ip dhcp client-profile <client プロファイル名>
no ip dhcp client-profile <client プロファイル名>
```

### ip dhcp server-profile <server プロファイル名>
- mode: `config`
```config
ip dhcp server-profile <server プロファイル名>
no ip dhcp server-profile <server プロファイル名>
450
```

### ip dhcp host-database
- mode: `config`
```config
ip dhcp host-database
no ip dhcp host-database
```

### command_75
- mode: `config`
```config
client-id {ascii < クライアント ID> | hex < クライアント ID>}
no client-id [ascii < クライアント ID> | hex < クライアント ID>]
```

### retries infinity
- mode: `config`
```config
retries infinity
no retries infinity
```

### command_77
- mode: `config`
```config
option-request classless-static-route {disable|enable [distance <ディスタンス値>]}
no option-request [classless-static-route {disable|enable [distance <ディスタンス値>}]]
453
```

### address <IPv4 アドレスの先頭アドレス > <IPv4 アドレスの最終アドレス >
- mode: `config`
```config
address <IPv4 アドレスの先頭アドレス > <IPv4 アドレスの最終アドレス >
no address [<IPv4 アドレスの先頭アドレス > <IPv4 アドレスの最終アドレス >]
```

### command_79
- mode: `config`
```config
dns < プライマリ DNS サーバアドレス > [< セカンダリ DNS サーバアドレス >]
no dns [< プライマリ DNS サーバアドレス > [< セカンダリ DNS サーバアドレス >]]
```

### domain <DNS ドメイン名 >
- mode: `config`
```config
domain <DNS ドメイン名 >
no domain [<DNS ドメイン名>]
```

