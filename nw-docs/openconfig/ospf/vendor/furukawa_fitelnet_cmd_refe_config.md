---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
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
- config
- router
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# Furukawa Fitelnet OSPFv2 / OSPFv3 (cmd refe config)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 75, 制約ルール数: 0

## コマンドテンプレート
### router ospf < インスタンス番号>
- mode: `config-router`
```config
router ospf < インスタンス番号>
no router ospf < インスタンス番号 >
```

### area < エリア ID> authentication [message-digest]
- mode: `config`
```config
area < エリア ID> authentication [message-digest]
no area < エリア ID> authentication [message-digest]
193
```

### area < エリア ID> default-cost < コスト値>
- mode: `config`
```config
area < エリア ID> default-cost < コスト値>
no area < エリア ID> default-cost [< コスト値 >]
```

### area < エリア ID> export-list < アクセスリスト番号 >
- mode: `config`
```config
area < エリア ID> export-list < アクセスリスト番号 >
no area < エリア ID> export-list < アクセスリスト番号>
```

### area < エリア ID> import-list < アクセスリスト番号>
- mode: `config`
```config
area < エリア ID> import-list < アクセスリスト番号>
no area < エリア ID> import-list < アクセスリスト番号>
```

### command_6
- mode: `config`
```config
area <エリア ID> nssa {translate {never | always | candidate [stability-interval < インターバル >]} | default-information-
originate [metric < メトリック値>] [metric-type < メトリックタイプ >] | no-redistribution | no-summary}
no area < エリア ID> nssa [translate {never | always | candidate [stability-interval < インターバル >]} | default-information-
originate [metric < メトリック値>] [metric-type < メトリックタイプ >] | no-redistribution | no-summary]
196
```

### command_7
- mode: `config`
```config
area < エリア ID> range {< ネットワークアドレス 1> < ネットマスク 1> | < ネットワークアドレス 1>/< プレフィッ
```

### command_8
- mode: `config`
```config
area < エリア ID> shortcut {default | disable | enable}
no area < エリア ID> shortcut [default | disable | enable]
```

### area < エリア ID> stub [no-summary]
- mode: `config`
```config
area < エリア ID> stub [no-summary]
no area < エリア ID> stub [no-summary]
199
```

### auto-cost reference-bandwidth <帯域 >
- mode: `config`
```config
auto-cost reference-bandwidth <帯域 >
no auto-cost reference-bandwidth [<帯域>]
```

### capability restart graceful
- mode: `config`
```config
capability restart graceful
no capability restart graceful
```

### compatible rfc1583
- mode: `config`
```config
compatible rfc1583
no compatible rfc1583
```

### default-metric < メトリック値>
- mode: `config`
```config
default-metric < メトリック値>
no default-metric [< メトリック値 >]
```

### distance <ディスタンス値>
- mode: `config`
```config
distance <ディスタンス値>
no distance <ディスタンス値 >
```

### command_15
- mode: `config`
```config
distance ospf {external | inter-area | intra-area} <ディスタンス値>
no distance ospf [{external | inter-area | intra-area} [<ディスタンス値>]]
204
```

### distribute-list < アクセスリスト番号 > out <広告する経路情報 >
- mode: `config`
```config
distribute-list < アクセスリスト番号 > out <広告する経路情報 >
no distribute-list < アクセスリスト番号> out < 広告する経路情報>
205
```

### distribute-list route-map <route-map名> in
- mode: `config`
```config
distribute-list route-map <route-map名> in
no distribute-list route-map <route-map名 > in
206
```

### instance-metric < インスタンスメトリック値>
- mode: `config`
```config
instance-metric < インスタンスメトリック値>
no instance-metric [< インスタンスメトリック値>]
```

### ip ospf authentication [message-digest | null]
- mode: `config`
```config
ip ospf authentication [message-digest | null]
no ip ospf authentication [message-digest | null]
```

### ip ospf authentication-key <認証キー >
- mode: `config`
```config
ip ospf authentication-key <認証キー >
no ip ospf authentication-key [<認証キー>]
```

### ip ospf cost <OSPF コスト値>
- mode: `config`
```config
ip ospf cost <OSPF コスト値>
no ip ospf cost [<OSPF コスト値>]
```

### ip ospf database-filter all out
- mode: `config`
```config
ip ospf database-filter all out
no ip ospf database-filter [all out]
```

### ip ospf dead-interval <dead-interval値>
- mode: `config`
```config
ip ospf dead-interval <dead-interval値>
no ip ospf dead-interval [<dead-interval値>]
210
```

### ip ospf disable all
- mode: `config`
```config
ip ospf disable all
no ip ospf disable all
```

### ip ospf hello-interval <送信間隔 >
- mode: `config`
```config
ip ospf hello-interval <送信間隔 >
no ip ospf hello-interval [<送信間隔>]
```

### ip ospf message-digest-key < キー ID> md5 <認証キー >
- mode: `config`
```config
ip ospf message-digest-key < キー ID> md5 <認証キー >
no ip ospf message-digest-key < キーID> [md5 < 認証キー>]
```

### ip ospf mtu <MTU長 >
- mode: `config`
```config
ip ospf mtu <MTU長 >
no ip ospf mtu [<MTU長 >]
```

### command_28
- mode: `config`
```config
ip ospf network {broadcast | non-broadcast| point-to-point}
no ip ospf network [broadcast | non-broadcast| point-to-point]
```

### ip ospf priority <優先度>
- mode: `config`
```config
ip ospf priority <優先度>
no ip ospf priority [<優先度>]
```

### ip ospf retransmit-interval <再送間隔>
- mode: `config`
```config
ip ospf retransmit-interval <再送間隔>
no ip ospf retransmit-interval [<再送間隔 >]
```

### ip ospf transmit-delay <遅延時間 >
- mode: `config`
```config
ip ospf transmit-delay <遅延時間 >
no ip ospf transmit-delay [<遅延時間 >]
```

### log-adjacency-changes [detail]
- mode: `config`
```config
log-adjacency-changes [detail]
no log-adjacency-changes [detail]
216
```

### maximum-paths <経路数 >
- mode: `config`
```config
maximum-paths <経路数 >
no maximum-paths
```

### max-metric router-lsa [on-startup <広告時間 >]
- mode: `config`
```config
max-metric router-lsa [on-startup <広告時間 >]
no max-metric router-lsa [on-startup <広告時間>]
```

### command_35
- mode: `config`
```config
neighbor <OSPF ネイバー > [priority <優先度>] [poll-interval < 送信間隔>]
no neighbor <OSPF ネイバー> [priority [< 優先度>]] [poll-interval [< 送信間隔>]]
```

### command_36
- mode: `config`
```config
network < ネットワークアドレス > <Wildcard マスク > area < エリア ID>
no network < ネットワークアドレス > <Wildcard マスク > area < エリア ID>
219
```

### opaque-lsa-capable
- mode: `config`
```config
opaque-lsa-capable
no opaque-lsa-capable
```

### ospf abr-type <ABR タイプ >
- mode: `config`
```config
ospf abr-type <ABR タイプ >
no ospf abr-type <ABR タイプ >
```

### ospf restart helper max-grace-period <許容値>
- mode: `config`
```config
ospf restart helper max-grace-period <許容値>
no ospf restart helper max-grace-period [<許容値>]
```

### command_40
- mode: `config`
```config
ospf restart helper policy {never | only-reload | only-upgrade}
no ospf restart helper policy [{never | only-reload | only-upgrade}]
222
```

### command_41
- mode: `config`
```config
overflow database external <MAXDBSIZE> <WAITTIME>
no overflow database external [<MAXDBSIZE> <WAITTIME>]
```

### command_42
- mode: `config-if`
```config
passive-interface < インタフェース名 > < インタフェース番号> [<IPv4 アドレス >]
no passive-interface < インタフェース名> < インタフェース番号 > [<IPv4 アドレス >]
```

### queue-length update <最大メッセージ (LSA)数>
- mode: `config`
```config
queue-length update <最大メッセージ (LSA)数>
no queue-length update [<最大メッセージ (LSA) 数>]
```

### command_44
- mode: `config`
```config
redistribute { <再広告する経路情報> | isakmp sa-up { local-prot1 | local-prot2 } | ospf < インスタンス番号>} [metric <
```

### refresh timer < リフレッシュ間隔 >
- mode: `config`
```config
refresh timer < リフレッシュ間隔 >
no refresh timer [< リフレッシュ間隔 >]
```

### router-id < ルータ ID>
- mode: `config`
```config
router-id < ルータ ID>
no router-id < ルータ ID>
227
```

### command_47
- mode: `config`
```config
summary-address < ネットワークアドレス > < ネットマスク > [not-advertise] [tag <tag値>]
no summary-address < ネットワークアドレス > < ネットマスク > [not-advertise] [tag [<tag 値>]]
```

### timers lsa arrival <lsa-hold>
- mode: `config`
```config
timers lsa arrival <lsa-hold>
no timers lsa arrival [<lsa-hold>]
```

### command_49
- mode: `config`
```config
timers throttle lsa <start-interval> <hold-interval> <max-interval>
no timers throttle lsa [<start-interval> <hold-interval> <max-interval>]
```

### command_50
- mode: `config`
```config
timers throttle spf <spf-start> <spf-hold> <spf-max-wait>
no timers throttle spf [<spf-start> <spf-hold> <spf-max-wait>]
230
```

### trap lsa maxage
- mode: `config`
```config
trap lsa maxage
no trap lsa [maxage]
```

### trap lsa originate
- mode: `config`
```config
trap lsa originate
no trap lsa [originate]
```

### trap tx-retransmit
- mode: `config`
```config
trap tx-retransmit
no trap tx-retransmit
```

### trap vlink-tx-retransmit
- mode: `config`
```config
trap vlink-tx-retransmit
no trap vlink-tx-retransmit
```

### area < エリア ID> virtual-link < ルータ ID>
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID>
no area < エリア ID> virtual-link < ルータ ID>
```

### command_56
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> authentication [message-digest | null]
no area < エリア ID> virtual-link < ルータ ID> authentication [message-digest | null]
234
```

### command_57
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> authentication-key < 認証キー>
no area < エリア ID> virtual-link < ルータ ID> authentication-key [<認証キー >]
```

### command_58
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> dead-interval <dead-interval値>
no area < エリア ID> virtual-link < ルータ ID> dead-interval <dead-interval値>
```

### command_59
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> hello-interval < 送信間隔>
no area < エリア ID> virtual-link < ルータ ID> hello-interval <送信間隔>
```

### command_60
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> message-digest-key < キーID> md5 < 認証キー>
no area < エリア ID> virtual-link < ルータ ID> message-digest-key [< キー ID>] [md5 [<認証キー >]]
237
```

### command_61
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> retransmit-interval <送信間隔 >
no area < エリア ID> virtual-link < ルータ ID> retransmit-interval <送信間隔>
238
```

### command_62
- mode: `config`
```config
area < エリア ID> virtual-link < ルータ ID> transmit-delay < 中継遅延時間>
no area < エリア ID> virtual-link < ルータ ID> transmit-delay <中継遅延時間 >
```

### router ipv6 ospf
- mode: `config-router`
```config
router ipv6 ospf
no router ipv6 ospf
```

### ipv6 ospf cost < コスト値>
- mode: `config`
```config
ipv6 ospf cost < コスト値>
no ipv6 ospf cost
```

### ipv6 ospf dead-interval <dead-interval値>
- mode: `config`
```config
ipv6 ospf dead-interval <dead-interval値>
no ipv6 ospf dead-interval
```

### ipv6 ospf display route single-line
- mode: `config`
```config
ipv6 ospf display route single-line
no ipv6 ospf display route single-line
```

### ipv6 ospf hello-interval <送信間隔>
- mode: `config`
```config
ipv6 ospf hello-interval <送信間隔>
no ipv6 ospf hello-interval
```

### ipv6 ospf mtu <MTU長>
- mode: `config`
```config
ipv6 ospf mtu <MTU長>
no ipv6 ospf mtu
```

### ipv6 ospf priority <優先度>
- mode: `config`
```config
ipv6 ospf priority <優先度>
no ipv6 ospf priority
```

### ipv6 ospf retransmit-interval <再送間隔 >
- mode: `config`
```config
ipv6 ospf retransmit-interval <再送間隔 >
no ipv6 ospf retransmit-interval
```

### ipv6 ospf transmit-delay <遅延時間>
- mode: `config`
```config
ipv6 ospf transmit-delay <遅延時間>
no ipv6 ospf transmit-delay
```

### ipv6 router ospf area < エリア ID>
- mode: `config-router`
```config
ipv6 router ospf area < エリア ID>
no ipv6 router ospf area < エリア ID>
```

### command_73
- mode: `config`
```config
summary-prefix < ネットワークアドレス >/< プレフィックス長> [not-advertise]
no summary-prefix < ネットワークアドレス >/< プレフィックス長> [not-advertise]
255
```

### timers spf <spf-delay> <spf-holdtime>
- mode: `config`
```config
timers spf <spf-delay> <spf-holdtime>
no timers spf <spf-delay> <spf-holdtime>
```

### command_75
- mode: `config-router`
```config
router ospf-vrf <VRF名 > < インスタンス番号> daemon-id < プロセス番号>
no router ospf-vrf <VRF名> < インスタンス番号 > daemon-id < プロセス番号 >
```

