---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: system
category: configuration
command_type: configure
openconfig_paths:
- /system
yang_modules:
- system/openconfig-aaa-radius.yang
- system/openconfig-aaa-tacacs.yang
- system/openconfig-aaa-types.yang
- system/openconfig-aaa.yang
- system/openconfig-alarm-types.yang
parent_index: openconfig/system/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- system
- furukawa_fitelnet
- hostname
- domain-name
- dns
- ntp
- clock
- furukawa
- fitelnet
- configuration
- operations
- cmd
- refe
- config
- ipv6
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# Furukawa Fitelnet System Configuration & Operations (cmd refe config)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### hostname < ホスト名 >
- mode: `config`
```config
hostname < ホスト名 >
```

### ipv6 dhcp host-
- mode: `config`
```config
ipv6 dhcp host-
```

### ntp authenticate
- mode: `config`
```config
ntp authenticate
no ntp authenticate
```

### ntp authentication-key < キー番号 > md5 <認証キー>
- mode: `config`
```config
ntp authentication-key < キー番号 > md5 <認証キー>
no ntp authentication-key < キー番号>
```

### command_5
- mode: `config-if`
```config
ntp [vrf <VRF 名 >] server <NTP サーバ > [linklocal-interface < インタフェース名 1> <インタフェース番号1＞]
```

### command_6
- mode: `config-if`
```config
no ntp [vrf <VRF名 >] server <NTP サーバ > [linklocal-interface < インタフェース名1> < インタフェース番号1＞]
```

### command_7
- mode: `config`
```config
ntp [vrf <VRF名 >] source < インタフェース名> < インタフェース番号 >
no ntp [vrf <VRF名>] source
```

### ntp trusted-key < キー番号>
- mode: `config`
```config
ntp trusted-key < キー番号>
no ntp trusted-key < キー番号 >
```

### sntp poll-interval <Polling間隔 >
- mode: `config`
```config
sntp poll-interval <Polling間隔 >
no sntp poll-interval [<Polling間隔 >]
```

### sntp retry limit <再送回数 > interval <再送間隔>
- mode: `config`
```config
sntp retry limit <再送回数 > interval <再送間隔>
no sntp retry [limit <再送回数> interval < 再送間隔 >]
```

### command_11
- mode: `config`
```config
sntp server dhcp <DHCP クライアントインタフェース > [version <NTP バージョン >] [source < 送信元インタフェー
```

### command_12
- mode: `config-if`
```config
sntp server <SNTP サーバ > [linklocal-interface <IPv6 インタフェース >] [version <NTP バージョン >] [source <送信元
```

### command_13
- mode: `config`
```config
no sntp server [dhcp <DHCP クライアントインタフェース > [version <NTP バージョン >] [source < 送信元インタ
```

### command_14
- mode: `config-if`
```config
no sntp server [<SNTP サーバ > [linklocal-interface <IPv6 インタフェース >] [version <NTP バージョン >] [source < 送
```

### interface <送信元インタフェース名> <送信元インタフェース番号>]
- mode: `config-if`
```config
interface <送信元インタフェース名> <送信元インタフェース番号>]
```

### interface <送信元インタフェース名> <送信元インタフェース番号>]]]
- mode: `config-if`
```config
interface <送信元インタフェース名> <送信元インタフェース番号>]]]
```

### command_17
- mode: `config`
```config
snmp-server community < コミュニティ名> [ro | rw] [vrf <VRF 名>] [< アクセスリスト番号>]
no snmp-server community < コミュニティ名> [ro | rw] [vrf <VRF 名>][< アクセスリスト番号>]
```

### snmp-server contact <管理者名>
- mode: `config`
```config
snmp-server contact <管理者名>
no snmp-server contact
```

### snmp-server enable traps [ トラップ種別 ]
- mode: `config`
```config
snmp-server enable traps [ トラップ種別 ]
no snmp-server enable traps
```

### snmp
- mode: `config`
```config
snmp
```

### command_21
- mode: `config`
```config
snmp-server [vrf <VRF名>] host <SNMP マネージャ > < コミュニティ名 > [v1 | v2c] [トラップ種別]
no snmp-server [vrf <VRF名>] host <SNMP マネージャ >
```

### snmp-server host-queue timeout < タイムアウト値>
- mode: `config`
```config
snmp-server host-queue timeout < タイムアウト値>
no snmp-server host-queue timeout
```

### snmp-server location <設置場所>
- mode: `config`
```config
snmp-server location <設置場所>
no snmp-server location
```

### snmp-server name < システム名称>
- mode: `config`
```config
snmp-server name < システム名称>
no snmp-server name
```

### snmp-server vrf <VRF名 > no-shutdown
- mode: `config`
```config
snmp-server vrf <VRF名 > no-shutdown
no snmp-server vrf <VRF名> no-shutdown
```

### snmp-server queue-length < メッセージ数 >
- mode: `config`
```config
snmp-server queue-length < メッセージ数 >
no snmp-server queue-length
```

### command_27
- mode: `config-if`
```config
snmp-server [vrf <VRF名>] source-interface < インタフェース名 > < インタフェース番号>
no snmp-server [vrf <VRF名>] source-interface
```

### snmp-server trap-timeout < タイムアウト値>
- mode: `config`
```config
snmp-server trap-timeout < タイムアウト値>
no snmp-server trap-timeout
```

### no snmp trap link-status < インタフェース名>
- mode: `config`
```config
no snmp trap link-status < インタフェース名>
snmp trap link-status < インタフェース名>
```

### no snmp trap link-status
- mode: `config`
```config
no snmp trap link-status
snmp trap link-status
```

### snmp-server engine-id <EngineID>
- mode: `config`
```config
snmp-server engine-id <EngineID>
no snmp-server engine-id [<EngineID>]
```

### command_32
- mode: `config`
```config
snmp-server group < グループ名> v3 {noauth | auth | priv} read {none | <view名>} write {none | <view名>} [vrf <VRF 名
```

### command_33
- mode: `config`
```config
no snmp-server group < グループ名 > [v3 {noauth | auth | priv} read {none | <view名>} write {none | view 名} [vrf <VRF 名
```

### command_34
- mode: `config`
```config
snmp-server [vrf <VRF名>] host <SNMP マネージャ > < ユーザ名 > v3 {noauth | auth | priv} [ トラップ種別 ]
no snmp-server [vrf <VRF名>] host <SNMP マネージャ > [< ユーザ名> v3 [{noauth | auth | priv} [ トラップ種別 ]]]
```

### command_35
- mode: `config`
```config
snmp-server user < ユーザ名> < グループ名> v3 [auth {md5 | sha} < 認証パスワード > [priv {des| aes 128}< 暗号化パス
```

### command_36
- mode: `config`
```config
no snmp-server user < ユーザ名 > [< グループ名 > v3 [auth {md5 | sha} <認証パスワード > [priv {des | aes 128} <暗号
```

### command_37
- mode: `config`
```config
snmp-server view <view名> <OID> {included | excluded}
no snmp-server view <view名> [<OID> {included | excluded}]
```

### no logging buffer
- mode: `config`
```config
no logging buffer
logging buffer
```

### command_39
- mode: `config`
```config
logging buffer facility {[no] < ファシリティ名称 > | all}
no logging buffer facility [[no] < ファシリティ名称 >]
```

### syslog 5
- mode: `config`
```config
syslog 5
```

### logging buffer level {< レベル名称> | < レベル番号>}
- mode: `config`
```config
logging buffer level {< レベル名称> | < レベル番号>}
no logging buffer level
```

### logging buffer timestamps {msec | year [msec]}
- mode: `config`
```config
logging buffer timestamps {msec | year [msec]}
no logging buffer timestamps [{msec | year [msec]}]
```

### no logging console
- mode: `config`
```config
no logging console
logging console
```

### command_44
- mode: `config`
```config
logging console facility {[no] < ファシリティ名称 > | all}
no logging console facility [[no] < ファシリティ名称 >]
```

### logging console level {< レベル名称 > | < レベル番号 >}
- mode: `config`
```config
logging console level {< レベル名称 > | < レベル番号 >}
no logging console level
```

### logging console timestamps {msec | year [msec]}
- mode: `config`
```config
logging console timestamps {msec | year [msec]}
no logging console timestamps [{msec | year [msec]}]
```

### logging facility {[no] < ファシリティ名称> | all}
- mode: `config`
```config
logging facility {[no] < ファシリティ名称> | all}
no logging facility [[no] < ファシリティ名称>]
```

### command_48
- mode: `config`
```config
logging filter < シーケンス番号 > < ログフィルタ名 > {send-traps | change-level {< レベル名称 > | < レベル番号 >} |
```

### command_49
- mode: `config`
```config
no logging filter < シーケンス番号 > [< ログフィルタ名 > [send-traps | change-level {< レベル名称> | < レベル番号 >}
```

### command_50
- mode: `config`
```config
logging fixed-facility {< ファシリティ名称 > | < ファシリティ値 >}
no logging fixed-facility [< ファシリティ名称 > | < ファシリティ値 >]
```

### command_51
- mode: `config`
```config
logging [vrf <VRF名>] host < 外部ログサーバ > [facility {all | < ファシリティ名称>} | level {< レベル名称> | < レベル
```

### no logging [vrf <VRF名 >] host <外部ログサーバ >
- mode: `config`
```config
no logging [vrf <VRF名 >] host <外部ログサーバ >
```

### logging host-queue length <最大メッセージ数 >
- mode: `config`
```config
logging host-queue length <最大メッセージ数 >
no logging host-queue length
```

### logging host-queue level {< レベル名称> | < レベル番号>}
- mode: `config`
```config
logging host-queue level {< レベル名称> | < レベル番号>}
no logging host-queue level
```

### logging host-queue timeout <最大保存時間>
- mode: `config`
```config
logging host-queue timeout <最大保存時間>
no logging host-queue timeout
```

### logging host-queue retry-interval <再送間隔>
- mode: `config`
```config
logging host-queue retry-interval <再送間隔>
no logging host-queue retry-interval
```

### command_57
- mode: `config-if`
```config
logging host <外部ログサーバ > facility {[no] < ファシリティ名称> | all} [linklocal-interface < インタフェース名> < イ
```

### command_58
- mode: `config`
```config
no logging host <外部ログサーバ > [facility [no] < ファシリティ名称>]
```

### no logging host <外部ログサーバ > level
- mode: `config-if`
```config
no logging host <外部ログサーバ > level
logging host <外部ログサーバ > level {< レベル名称> | < レベル番号 >} [linklocal-interface < インタフェース名> < イ
```

### logging level {< レベル名称 > | < レベル番号 >}
- mode: `config`
```config
logging level {< レベル名称 > | < レベル番号 >}
no logging level
```

### syslog filter < ログフィルタ名 >
- mode: `config`
```config
syslog filter < ログフィルタ名 >
no syslog filter < ログフィルタ名>
```

### command_62
- mode: `config-if`
```config
logging [vrf <VRF名>] source-interface < インタフェース名> < インタフェース番号>
no logging [vrf <VRF名 >] source-interface
```

### logging suppress-repeated
- mode: `config`
```config
logging suppress-repeated
no logging suppress-repeated
```

### logging telnet
- mode: `config`
```config
logging telnet
no logging telnet
```

### logging telnet facility {[no] < ファシリティ名称> | all}
- mode: `config`
```config
logging telnet facility {[no] < ファシリティ名称> | all}
no logging telnet facility [[no] < ファシリティ名称>]
```

### logging telnet level {< レベル名称 > | < レベル番号 >}
- mode: `config`
```config
logging telnet level {< レベル名称 > | < レベル番号 >}
no logging telnet level
```

### logging telnet timestamps {msec | year [msec]}
- mode: `config`
```config
logging telnet timestamps {msec | year [msec]}
no logging telnet timestamps [{msec | year [msec]}]
```

### command_68
- mode: `config`
```config
logging file file-name < パス及びファイル名> [size < 最大ファイルサイズ >][w-interval <書き込み間隔>] [w-messages
```

### command_69
- mode: `config`
```config
no logging file file-name [< パス及びファイル名 > [size < 最大ファイルサイズ >][w-interval < 書き込み間隔 >] [w-
```

### logging file facility {[no] < ファシリティ名称 > | all}
- mode: `config`
```config
logging file facility {[no] < ファシリティ名称 > | all}
no logging file facility [[no] < ファシリティ名称 > | all]
```

### logging file level {< レベル名称 > | < レベル番号 >}
- mode: `config`
```config
logging file level {< レベル名称 > | < レベル番号 >}
no logging file level
```

### logging file timestamps {msec | year [msec]}
- mode: `config`
```config
logging file timestamps {msec | year [msec]}
no logging file timestamps [{msec | year [msec]}]
```

### syslog format bsd
- mode: `config`
```config
syslog format bsd
no syslog format bsd
```

### logging enable interface address-change
- mode: `config-if`
```config
logging enable interface address-change
no logging enable interface address-change
```

### description <説明 >
- mode: `config`
```config
description <説明 >
no description <説明>
```

### router bgp 64496
- mode: `config-router`
```config
router bgp 64496
```

### logging on
- mode: `config`
```config
logging on
no logging [on]
```

### command_78
- mode: `config`
```config
dns {< プライマリ DNS サーバアドレス >} [< セカンダリ DNS サーバアドレス >]
no dns {< プライマリ DNS サーバアドレス >} [< セカンダリ DNS サーバアドレス >]
```

### interface < インタフェース番号>
- mode: `config-if`
```config
interface < インタフェース番号>
no interface < インタフェース番号 >
```

### ip address <IPv4 アドレス > < ネットマスク >
- mode: `config`
```config
ip address <IPv4 アドレス > < ネットマスク >
no ip address [<IPv4 アドレス > < ネットマスク >]
```

