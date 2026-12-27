---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: qos
category: configuration
command_type: configure
openconfig_paths:
- /qos
yang_modules:
- qos/openconfig-qos-elements.yang
- qos/openconfig-qos-interfaces.yang
- qos/openconfig-qos-mem-mgmt.yang
- qos/openconfig-qos-types.yang
- qos/openconfig-qos.yang
parent_index: openconfig/qos/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- qos
- furukawa_fitelnet
- classifier
- queue
- scheduler
- policer
- shaper
- furukawa
- fitelnet
- quality
- service
- cmd
- refe
- config
- class-map
- match-all
- match-any
- match
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: qos | Mode: repo]
[OpenConfig: /qos]
[ParentIndex: openconfig/qos/INDEX.md]

# Furukawa Fitelnet Quality of Service (QoS) (cmd refe config)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 69, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### class-map <class-map名 >
- mode: `config`
```config
class-map <class-map名 >
no class-map <class-map名>
```

### match-all
- mode: `config`
```config
match-all
no match-all
```

### match-any
- mode: `config`
```config
match-any
no match-any
```

### match 802.1p priority <802.1p priority値>
- mode: `config`
```config
match 802.1p priority <802.1p priority値>
no match 802.1p priority <802.1p priority値>
869
```

### match any
- mode: `config`
```config
match any
no match any
```

### match ip access-group < アクセスリスト番号 >
- mode: `config`
```config
match ip access-group < アクセスリスト番号 >
no match ip access-group < アクセスリスト番号>
```

### match ip dscp {<DSCP 値>|<DSCP 名 >}
- mode: `config`
```config
match ip dscp {<DSCP 値>|<DSCP 名 >}
no match ip dscp {<DSCP値>|<DSCP 名>}
871
```

### command_8
- mode: `config`
```config
match ip precedence {<precedence値>|<precedence 名>}
no match ip precedence {<precedence値 >|<precedence名 >}
```

### match local-source
- mode: `config`
```config
match local-source
no match local-source
```

### match ipv6 access-group < アクセスリスト番号>
- mode: `config`
```config
match ipv6 access-group < アクセスリスト番号>
no match ipv6 access-group < アクセスリスト番号 >
873
```

### match mac access-group < アクセスリスト番号>
- mode: `config`
```config
match mac access-group < アクセスリスト番号>
no match mac access-group < アクセスリスト番号 >
```

### match mac unknown-unicast
- mode: `config`
```config
match mac unknown-unicast
no match mac unknown-unicast
```

### match mac stag-priority < プライオリティ値 >
- mode: `config`
```config
match mac stag-priority < プライオリティ値 >
no match mac stag-priority < プライオリティ値>
875
```

### match mac ctag-priority < プライオリティ値>
- mode: `config`
```config
match mac ctag-priority < プライオリティ値>
no match mac ctag-priority < プライオリティ値 >
```

### match policy-flag < フラグ番号 > <状態>
- mode: `config`
```config
match policy-flag < フラグ番号 > <状態>
no match policy-flag < フラグ番号> < 状態 >
```

### match ip input-port gigaethernet < インタフェース番号 >
- mode: `config`
```config
match ip input-port gigaethernet < インタフェース番号 >
no match ip input-port gigaethernet < インタフェース番号>
877
```

### match ip input-port lte-module < インタフェース番号 >
- mode: `config`
```config
match ip input-port lte-module < インタフェース番号 >
no match ip input-port lte-module < インタフェース番号>
```

### match ip input-port usb < インタフェース番号 >
- mode: `config`
```config
match ip input-port usb < インタフェース番号 >
no match ip input-port usb < インタフェース番号>
```

### match ipv6 input-port gigaethernet < インタフェース番号>
- mode: `config`
```config
match ipv6 input-port gigaethernet < インタフェース番号>
no match ipv6 input-port gigaethernet < インタフェース番号>
```

### match ipv6 input-port usb < インタフェース番号>
- mode: `config`
```config
match ipv6 input-port usb < インタフェース番号>
no match ipv6 input-port usb < インタフェース番号 >
```

### match mac input-port gigaethernet < インタフェース番号>
- mode: `config`
```config
match mac input-port gigaethernet < インタフェース番号>
no match mac input-port gigaethernet < インタフェース番号 >
```

### match qos-group <QoS グループ値 >
- mode: `config`
```config
match qos-group <QoS グループ値 >
no match qos-group <QoS グループ値>
```

### policy-map <policy-map名>
- mode: `config`
```config
policy-map <policy-map名>
no policy-map <policy-map名>
```

### class {<class-map名> | class-default}
- mode: `config`
```config
class {<class-map名> | class-default}
no class {<class-map名> | class-default}
```

### command_25
- mode: `config`
```config
bandwidth {profile <bandwidth プロファイル名 > | shared <共有 bandwidth ID>}
no bandwidth [profile <bandwidth プロファイル名 > | shared <共有 bandwidth ID>]
```

### count
- mode: `config`
```config
count
no count
```

### drop
- mode: `config`
```config
drop
no drop
```

### extended-queue < プライオリティ値 > < キューID>
- mode: `config`
```config
extended-queue < プライオリティ値 > < キューID>
no extended-queue [< プライオリティ値> < キューID>]
```

### command_29
- mode: `config`
```config
police single cir <CIR 値 > cbs <CBS 値> conform-action < アクション *> exceed-action < アクション *>
police tr-tcm cir <CIR 値> cbs <CBS 値> pir <PIR 値> pbs <PBS 値> conform-action < アクション *> partialconform-
action < アクション *> exceed-action < アクション *>
no police [{single cir <CIR 値 > cbs <CBS 値 > conform-action < アクション *> exceed-action < アクション *> | tr-tcm
cir <CIR 値> cbs <CBS 値> pir <PIR 値> pbs <PBS 値> conform-action < アクション *> partialconform-action < アク
```

### policing-header <補正値>
- mode: `config`
```config
policing-header <補正値>
no policing-header [<補正値 >]
```

### command_31
- mode: `config`
```config
queue { besteffort | express | normal < キュー ID> }
no queue [{ besteffort | express | normal < キューID> }]
```

### search-sequence <検索優先度>
- mode: `config`
```config
search-sequence <検索優先度>
no search-sequence [<検索優先度 >]
```

### service-policy <policy-map名>
- mode: `config`
```config
service-policy <policy-map名>
no service-policy [<policy-map名>]
```

### set 802.1p priority < プライオリティ値 >
- mode: `config`
```config
set 802.1p priority < プライオリティ値 >
no set 802.1p priority [< プライオリティ値>]
```

### set ip dscp <DSCP値 >
- mode: `config`
```config
set ip dscp <DSCP値 >
no set ip dscp [ <DSCP値>]
```

### set ip prec <precedence値>
- mode: `config`
```config
set ip prec <precedence値>
no set ip prec [<precedence値>
```

### set ipv6 dscp <DSCP値>
- mode: `config`
```config
set ipv6 dscp <DSCP値>
no set ipv6 dscp [ <dscp>]
```

### set ipv6 traffic-class < トラフィッククラス値>
- mode: `config`
```config
set ipv6 traffic-class < トラフィッククラス値>
no set ipv6 traffic-class [< トラフィッククラス値>]
```

### set mac stag-priority <stag-priority>
- mode: `config`
```config
set mac stag-priority <stag-priority>
no set mac stag-priority [<stag-priority>]
```

### set qos-group <QoS グループ値 >
- mode: `config`
```config
set qos-group <QoS グループ値 >
no set qos-group [<QoS グループ値>]
```

### transmit
- mode: `config`
```config
transmit
no transmit
```

### traffic-manager network
- mode: `config`
```config
traffic-manager network
no traffic-manager network
```

### rate-limit <num>
- mode: `config`
```config
rate-limit <num>
no rate-limit [ <num> ]
```

### command_44
- mode: `config`
```config
port scheduler { < インタフェース名 > < インタフェース番号> | tunnel | <id> < ポートスケジューラ名 > } < ポートプ
```

### command_45
- mode: `config`
```config
to-host protocol {ipv4 | ipv6} < プロトコル名 > policer <id>
no to-host protocol {ipv4 | ipv6} < プロトコル名> [policer <id>]
```

### command_46
- mode: `config`
```config
to-host police <id> single cir <cir> cbs <cbs> conform-action {transmit | drop} exceed-action {transmit | drop}
no to-host police <id> [single cir <cir> cbs <cbs> conform-action {transmit | drop} exceed-action {transmit | drop} ]
905
```

### command_47
- mode: `config`
```config
to-host reason {<要因 ID> | {ipv4 | ipv6} <要因名 > | arp | pppoe-discovery | pppoe-session} policer <id>
no to-host reason {<要因ID> | {ipv4 | ipv6} < 要因名> | arp |pppoe-discovery | pppoe-session} policer <id>
```

### port profile <port プロファイル名>
- mode: `config`
```config
port profile <port プロファイル名>
no port profile <port プロファイル名 >
```

### frame-overhead < フレームオーバヘッド長 >
- mode: `config`
```config
frame-overhead < フレームオーバヘッド長 >
no frame-overhead [< フレームオーバヘッド長>]
```

### shape pir < シェーピングレート > [pbs < バーストサイズ >]
- mode: `config`
```config
shape pir < シェーピングレート > [pbs < バーストサイズ >]
no shape [pir < シェーピングレート > pbs < バーストサイズ >]
```

### command_51
- mode: `config`
```config
subport <num> shape cir { <cir> | port-percent <port-percent> } [ cbs <cbs> ] [ borrow ]
no subport <num> shape [ cir { <cir> | port-percent <port-percent> } [ cbs <cbs> ] [ borrow ] ]
910
```

### command_52
- mode: `config`
```config
shared-bandwidth <共有bandwidth ID> profile <bandwidth プロファイル名>
no shared-bandwidth <共有 bandwidth ID> [profile <bandwidth プロファイル名>]
911
```

### bandwidth profile <bandwidth プロファイル名>
- mode: `config`
```config
bandwidth profile <bandwidth プロファイル名>
no bandwidth profile <bandwidth プロファイル名 >
```

### command_54
- mode: `config`
```config
shape { cir { <cir> | port-percent <port-percent> | subport-percent <subport-percent> } [ cbs <cbs> ] [ borrow ] | [ borrow ] }
no shape [ cir { <cir> | port-percent <port-percent> | subport-percent <subport-percent> } [ cbs <cbs> ] [ borrow ] | [
borrow ] ]
```

### subport < サブポート ID>
- mode: `config`
```config
subport < サブポート ID>
no subport [ < サブポート ID> ]
```

### priority < priority >
- mode: `config`
```config
priority < priority >
no priority [ < priority > ]
```

### parent < port-scheduler-name >
- mode: `config`
```config
parent < port-scheduler-name >
no parent [ < port-scheduler-name > ]
```

### command_58
- mode: `config`
```config
queue normal < キューID> rate {< レート > | weight <WFQ 重み>}
no queue normal < キューID> rate [{< レート > | weight <WFQ 重み >}]
```

### command_59
- mode: `config`
```config
queue {besteffort | express | normal < キューID>} limit < 最大キュー長>
no queue {besteffort | express | normal < キューID>} limit [< 最大キュー長>[byte < 最大バイト長 >]]
```

### traffic-manager extended
- mode: `config`
```config
traffic-manager extended
no traffic-manager extended
```

### priority 802.1p mapping < プライオリティ > < キューID >
- mode: `config`
```config
priority 802.1p mapping < プライオリティ > < キューID >
no priority 802.1p mapping < プライオリティ > < キュー ID >]
```

### command_62
- mode: `config`
```config
priority untagged mapping < インタフェース名 > < インタフェース番号> < キュー ID>
no priority untagged mapping < インタフェース名> < インタフェース番号 > [< キュー ID>]
```

### set service-policy <データコネクト用ポリシーマップ ID>
- mode: `config`
```config
set service-policy <データコネクト用ポリシーマップ ID>
no set service-policy [<データコネクト用ポリシーマップ ID>]
```

### command_64
- mode: `config`
```config
ngn sip agent < エントリ番号 > service-policy <データコネクト用ポリシーマップ ID>
no ngn sip agent < エントリ番号> service-policy [< データコネクト用ポリシーマップ ID>]
```

### dataconnect-policy-map <データコネクト用ポリシーマップ ID>
- mode: `config`
```config
dataconnect-policy-map <データコネクト用ポリシーマップ ID>
no dataconnect-policy-map <データコネクト用ポリシーマップ ID>
```

### burst < バーストサイズ >
- mode: `config`
```config
burst < バーストサイズ >
no burst [< バーストサイズ >]
```

### command_67
- mode: `config`
```config
queue {besteffort | express | normal < キューID>} limit {base < 倍数 > | <packets>}
no queue {besteffort | express | normal < キューID>} limit [{base [<倍数>] | <packets>}]
```

### command_68
- mode: `config`
```config
match-list < マッチリスト番号 > {local-source | dscp <dscp値>} queue {besteffort | express | normal < キュー ID>}
no match-list < マッチリスト番号> [{local-source | dscp <dscp 値 >} queue {besteffort | express | normal < キューID>}]
```

### set dscp <dscp値>
- mode: `config`
```config
set dscp <dscp値>
no set dscp [<dscp値 >]
```

