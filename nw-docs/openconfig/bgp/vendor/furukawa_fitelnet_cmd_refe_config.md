---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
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
- config
- router
- no
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# Furukawa Fitelnet Border Gateway Protocol (BGP) (cmd refe config)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## コマンドテンプレート
### router bgp <AS番号 >
- mode: `config-router`
```config
router bgp <AS番号 >
no router bgp <AS番号>
```

### bgp aggregate-nexthop-check
- mode: `config`
```config
bgp aggregate-nexthop-check
no bgp aggregate-nexthop-check
```

### bgp anvl-dampening-config
- mode: `config`
```config
bgp anvl-dampening-config
no bgp anvl-dampening-config
```

### no bgp extended-asn-cap
- mode: `config`
```config
no bgp extended-asn-cap
bgp extended-asn-cap
```

### no bgp extended-message-cap
- mode: `config`
```config
no bgp extended-message-cap
bgp extended-message-cap
```

### bgp rfc1771-path-select
- mode: `config`
```config
bgp rfc1771-path-select
no bgp rfc1771-path-select
```

### bgp rfc1771-strict
- mode: `config`
```config
bgp rfc1771-strict
no bgp rfc1771-strict
```

### command_8
- mode: `config`
```config
ip as-path access-list < アクセスリスト名> {deny | permit} < 正規表現>
no ip as-path access-list < アクセスリスト名 > [{deny | permit} <正規表現>]
264
```

### command_9
- mode: `config`
```config
ip community-list {<1-99> | standard < コミュニティリスト名>} {deny | permit} < コミュニティ属性 >
ip community-list {<100-199> | expanded < コミュニティリスト名>} {deny | permit} < 正規表現>
no ip community-list {<1-99> | standard < コミュニティリスト名 >} [{deny | permit} < コミュニティ属性>]
no ip community-list {<100-199> | expanded < コミュニティリスト名 >} [{deny | permit} <正規表現 >]
265
```

### command_10
- mode: `config`
```config
ip extcommunity-list {<1 - 99> | <拡張コミュニティリスト名 >} {permit | deny} rt <拡張コミュニティ属性>
ip extcommunity-list {<100 - 199> | expanded <拡張コミュニティリスト名>} {permit | deny} < 正規表現 >
no ip extcommunity-list {<1 - 99> | <拡張コミュニティリスト名>} {permit | deny} rt <拡張コミュニティ属性>
no ip extcommunity-list {<100 - 199> | expanded <拡張コミュニティリスト名>} {permit | deny} < 正規表現>
no ip extcommunity-list {<拡張コミュニティリスト番号 > | <拡張コミュニティリスト名 > | expanded <拡張コミュ
```

### bgp always-compare-med
- mode: `config`
```config
bgp always-compare-med
no bgp always-compare-med
```

### bgp bestpath as-path ignore
- mode: `config`
```config
bgp bestpath as-path ignore
no bgp bestpath as-path ignore
```

### bgp bestpath compare-routerid
- mode: `config`
```config
bgp bestpath compare-routerid
no bgp bestpath compare-routerid
```

### bgp bestpath igp-metric ignore
- mode: `config`
```config
bgp bestpath igp-metric ignore
no bgp bestpath igp-metric ignore
```

### bgp bestpath med missing-as-worst
- mode: `config`
```config
bgp bestpath med missing-as-worst
no bgp bestpath med missing-as-worst
270
```

### bgp bundle-time <bundle time値 >
- mode: `config`
```config
bgp bundle-time <bundle time値 >
no bgp bundle-time [<bundle time値>]
```

### no bgp client-to-client reflection
- mode: `config`
```config
no bgp client-to-client reflection
bgp client-to-client reflection
```

### bgp cluster-id < クラスタ ID>
- mode: `config`
```config
bgp cluster-id < クラスタ ID>
no bgp cluster-id [< クラスタ ID>]
```

### command_19
- mode: `config`
```config
bgp dampening [<HALFLIFE>[<REUSE> <SUPPRESS> <MAXSUPPRESS>]]
no bgp dampening [<HALFLIFE> <REUSE> <SUPPRESS> <MAXSUPPRESS>]
```

### no bgp default ipv4-unicast
- mode: `config`
```config
no bgp default ipv4-unicast
bgp default ipv4-unicast
```

### command_21
- mode: `config`
```config
bgp default local-preference <LOCAL-PREFERENCE値 >
no bgp default local-preference [<LOCAL-PREFERENCE値 >]
```

### bgp deterministic-med
- mode: `config`
```config
bgp deterministic-med
no bgp deterministic-med
```

### bgp dynamic-policy-apply
- mode: `config`
```config
bgp dynamic-policy-apply
no bgp dynamic-policy-apply
```

### bgp enforce-first-as
- mode: `config`
```config
bgp enforce-first-as
no bgp enforce-first-as
```

### no bgp fast-external-failover
- mode: `config`
```config
no bgp fast-external-failover
bgp fast-external-failover
```

### command_26
- mode: `config`
```config
bgp listen range < ネットワークアドレス > peer-group <peer-group名 >
no bgp listen range < ネットワークアドレス > [peer-group <peer-group 名>]
```

### bgp log-neighbor-changes
- mode: `config`
```config
bgp log-neighbor-changes
no bgp log-neighbor-changes
```

### bgp log-update-error
- mode: `config`
```config
bgp log-update-error
no bgp log-update-error
```

### bgp multi-path [relax]
- mode: `config`
```config
bgp multi-path [relax]
no bgp multi-path [relax]
```

### bgp network import-check
- mode: `config`
```config
bgp network import-check
no bgp network import-check
```

### bgp nexthop-validation-timer <wait-time値>
- mode: `config`
```config
bgp nexthop-validation-timer <wait-time値>
no bgp nexthop-validation-timer [<wait-time値>]
```

### bgp router-id < ルータ ID>
- mode: `config`
```config
bgp router-id < ルータ ID>
no bgp router-id [< ルータ ID>]
```

### command_33
- mode: `config`
```config
distance <ディスタンス値> < ネットワークアドレス > < ネットマスク > [< アクセスリスト番号 >]
no distance <ディスタンス値 > < ネットワークアドレス > < ネットマスク > [< アクセスリスト番号>]
```

### command_34
- mode: `config`
```config
distance bgp <EBGP ディスタンス値> <IBGP ディスタンス値 > <localディスタンス値>
no distance bgp [<EBGPディスタンス値> <IBGP ディスタンス値> <localディスタンス値 >]
```

### command_35
- mode: `config`
```config
neighbor <BGP ピア > advertisement-interval <interval>
no neighbor <BGP ピア > advertisement-interval [<interval>]
```

### command_36
- mode: `config`
```config
neighbor <BGP ピア > advertisement-limit <limit-value>
no neighbor <BGP ピア > advertisement-limit [<limit-value>]
```

### command_37
- mode: `config`
```config
neighbor <BGP ピア > capability route-refresh {enable | disable}
no neighbor <BGP ピア > capability route-refresh [enable | disable]
286
```

### neighbor <BGP ピア > description <名称>
- mode: `config`
```config
neighbor <BGP ピア > description <名称>
no neighbor <BGP ピア > description
```

### neighbor <BGP ピア > dont-capability-negotiate
- mode: `config`
```config
neighbor <BGP ピア > dont-capability-negotiate
no neighbor <BGP ピア > dont-capability-negotiate
```

### neighbor <BGP ピア > ebgp-multihop <最大ホップ数>
- mode: `config`
```config
neighbor <BGP ピア > ebgp-multihop <最大ホップ数>
no neighbor <BGP ピア > ebgp-multihop [< 最大ホップ数 >]
```

### neighbor <BGP ピア > enforce-multihop
- mode: `config`
```config
neighbor <BGP ピア > enforce-multihop
no neighbor <BGP ピア > enforce-multihop
289
```

### command_42
- mode: `config`
```config
neighbor <BGP ピア > fall-over bfd-map <bfd-map 名 >
no neighbor <BGP ピア > fall-over bfd-map <bfd-map 名 >
```

### command_43
- mode: `config-if`
```config
neighbor <BGP ピア > interface < インタフェース名> < インタフェース番号>
no neighbor <BGP ピア > interface < インタフェース名> < インタフェース番号>
```

### neighbor <BGP ピア > local-as <AS 番号 >
- mode: `config`
```config
neighbor <BGP ピア > local-as <AS 番号 >
no neighbor <BGP ピア > local-as [<AS 番号>]
```

### neighbor <BGP ピア > override-capability
- mode: `config`
```config
neighbor <BGP ピア > override-capability
no neighbor <BGP ピア > override-capability
292
```

### neighbor <BGP ピア > passive
- mode: `config`
```config
neighbor <BGP ピア > passive
no neighbor <BGP ピア > passive
```

### neighbor <BGP ピア > password < パスワード >
- mode: `config`
```config
neighbor <BGP ピア > password < パスワード >
no neighbor <BGP ピア > password
```

### neighbor <BGP ピア > peer-group <peer-group名 >
- mode: `config`
```config
neighbor <BGP ピア > peer-group <peer-group名 >
no neighbor <BGP ピア > peer-group [<peer-group 名>]
```

### neighbor <peer-group名 > peer-group
- mode: `config`
```config
neighbor <peer-group名 > peer-group
no neighbor <peer-group名> peer-group
```

### neighbor <BGP ピア > port < ポート番号>
- mode: `config`
```config
neighbor <BGP ピア > port < ポート番号>
no neighbor <BGP ピア > port [< ポート番号 >]
```

### neighbor <BGP ピア > remote-as <AS番号>
- mode: `config`
```config
neighbor <BGP ピア > remote-as <AS番号>
no neighbor <BGP ピア > remote-as <AS番号 >
```

### neighbor <BGP ピア > retain-stale time <経路情報保持時間 >
- mode: `config`
```config
neighbor <BGP ピア > retain-stale time <経路情報保持時間 >
no neighbor <BGP ピア > retain-stale time [< 経路情報保持時間>]
297
```

### neighbor <BGP ピア > shutdown
- mode: `config`
```config
neighbor <BGP ピア > shutdown
no neighbor <BGP ピア > shutdown
```

### neighbor <BGP ピア > start-interval <再接続待ち時間>
- mode: `config`
```config
neighbor <BGP ピア > start-interval <再接続待ち時間>
no neighbor <BGP ピア > start-interval [< 再接続待ち時間>]
```

### neighbor <BGP ピア > strict-capability-match
- mode: `config`
```config
neighbor <BGP ピア > strict-capability-match
no neighbor <BGP ピア > strict-capability-match
```

### command_56
- mode: `config`
```config
neighbor <BGP ピア > timers {<Keepalive-interval> <Holdtime> | connect <Connect-timer>}
no neighbor <BGP ピア > timers [<Keepalive-interval> <Holdtime> | connect [<Connect-timer>]]
300
```

### command_57
- mode: `config`
```config
neighbor <BGP ピア > update-source {< インタフェース名> < インタフェース番号> | < 送信元アドレス>}
no neighbor <BGP ピア > update-source [< インタフェース名> [< インタフェース番号 >] | <送信元アドレス >]
301
```

### neighbor <BGP ピア > version {4 | draft}
- mode: `config`
```config
neighbor <BGP ピア > version {4 | draft}
no neighbor <BGP ピア > version [4 | draft]
302
```

### neighbor <BGP ピア > weight <weight値>
- mode: `config`
```config
neighbor <BGP ピア > weight <weight値>
no neighbor <BGP ピア > weight [<weight 値 >]
```

### timers bgp <Keepalive interval> <Holdtime>
- mode: `config`
```config
timers bgp <Keepalive interval> <Holdtime>
no timers bgp [<Keepalive interval> <Holdtime>]
```

### address-family ipv4 unicast
- mode: `config`
```config
address-family ipv4 unicast
no address-family ipv4 unicast
```

### command_62
- mode: `config`
```config
aggregate-address {< ネットワークアドレス > < ネットマスク > | < ネットワークアドレス >/< プレフィックス長>}
```

### default-information originate
- mode: `config`
```config
default-information originate
no default-information originate
```

### neighbor <BGP ピア > activate
- mode: `config`
```config
neighbor <BGP ピア > activate
no neighbor <BGP ピア > activate
```

### neighbor <BGP ピア > allowas-in [<許可数 >]
- mode: `config`
```config
neighbor <BGP ピア > allowas-in [<許可数 >]
no neighbor <BGP ピア > allowas-in [< 許可数>]
```

### neighbor <BGP ピア > as-override
- mode: `config`
```config
neighbor <BGP ピア > as-override
no neighbor <BPG ピア > as-override
309
```

### command_67
- mode: `config`
```config
neighbor <BGP ピア > attribute-unchanged [as-path] [med] [next-hop]
no neighbor <BGP ピア > attribute-unchanged [as-path] [med] [next-hop]
310
```

### neighbor <BGP ピア > capability graceful-restart
- mode: `config`
```config
neighbor <BGP ピア > capability graceful-restart
no neighbor <BGP ピア > capability graceful-restart
311
```

### command_69
- mode: `config`
```config
neighbor <BGP ピア > default-originate [route-map <route-map名 >]
no neighbor <BGP ピア >} default-originate [route-map <route-map 名 >]
```

### neighbor <BGP ピア > disable-nexthop-validation
- mode: `config`
```config
neighbor <BGP ピア > disable-nexthop-validation
no neighbor <BGP ピア > disable-nexthop-validation
```

### command_71
- mode: `config`
```config
neighbor <BGP ピア > distribute-list < アクセスリスト番号> {in | out}
no neighbor <BGP ピア > distribute-list < アクセスリスト番号> {in | out}
```

### command_72
- mode: `config`
```config
neighbor <BGP ピア > filter-list < アクセスリスト名> {in | out}
no neighbor <BGP ピア > filter-list [< アクセスリスト名> {in | out}]
```

### command_73
- mode: `config`
```config
neighbor <BGP ピア > maximum-prefix < プレフィックス数> {< 割合> | warning-only}
no neighbor <BGP ピア > maximum-prefix [< プレフィックス数> [warning-only]]
315
```

### neighbor <BGP ピア > next-hop-self
- mode: `config`
```config
neighbor <BGP ピア > next-hop-self
no neighbor <BGP ピア > next-hop-self
316
```

### command_75
- mode: `config`
```config
neighbor <BGP ピア > prefix-list < プレフィックスリスト名> {in | out}
no neighbor <BGP ピア > prefix-list [< プレフィックスリスト名> {in | out}]
```

### neighbor <BGP ピア > remove-private-as
- mode: `config`
```config
neighbor <BGP ピア > remove-private-as
no neighbor <BGP ピア > remove-private-as
```

### command_77
- mode: `config`
```config
neighbor <BGP ピア > route-map <route-map名> {in | out}
no neighbor <BGP ピア > route-map <route-map名 > {in | out}
```

### neighbor <BGP ピア > route-reflector-client
- mode: `config`
```config
neighbor <BGP ピア > route-reflector-client
no neighbor <BGP ピア > route-reflector-client
```

### neighbor <BGP ピア > route-server-client
- mode: `config`
```config
neighbor <BGP ピア > route-server-client
no neighbor <BGP ピア > route-server-client
```

### command_80
- mode: `config`
```config
neighbor <BGP ピア > send-community {both | extended | standard}
no neighbor <BGP ピア > send-community [both | extended | standard]
```

