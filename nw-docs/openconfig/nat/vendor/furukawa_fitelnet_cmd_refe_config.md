---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: nat
category: configuration
command_type: configure
openconfig_paths:
- /nat
yang_modules:
- nat/openconfig-nat.yang
parent_index: openconfig/nat/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- nat
- furukawa_fitelnet
- napt
- pat
- masquerade
- ip nat
- translation
- furukawa
- fitelnet
- network
- address
- cmd
- refe
- config
- ip
parameters:
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_2
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_3
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_4
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_5
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_6
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_7
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_8
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: subnet_mask
  type: ipv4_mask
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: nat | Mode: repo]
[OpenConfig: /nat]
[ParentIndex: openconfig/nat/INDEX.md]

# Furukawa Fitelnet Network Address Translation (NAT) (cmd refe config)

## 共通概念
- OpenConfig領域: Network Address Translation (NAT) (/nat)
- 抽出コマンドテンプレート数: 47, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_2`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_3`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_4`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_5`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_6`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_7`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_8`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `subnet_mask`: type=ipv4_mask, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`

## コマンドテンプレート
### ip nat list 1 {{ip_address}} {{ip_address_2}}
- mode: `config-if`
```config
ip nat list 1 {{ip_address}} {{ip_address_2}}
ip nat pool 1 {{ip_address_3}} {{ip_address_4}}
interface port-channel 1
ip nat inside source list 1 pool 1 ------------------------(1)
ip nat inside source static {{ip_address_5}} {{ip_address_6}} -------------------(2)
ip nat inside source static-subnet {{ip_address_7}} {{ip_address_8}} {{subnet_mask}} -------(3)
```

### command_2
- mode: `config`
```config
ip nat pool <pool番号> < 変換後のアドレス：開始 > <変換後のアドレス：終了>
no ip nat pool <pool番号 >
```

### command_3
- mode: `config`
```config
ip nat list <NAT リスト番号> {any | < 送信元アドレス > < ワイルドカードマスク >}
no ip nat list <NAT リスト番号 >
```

### ip nat type <NAT変換タイプ >
- mode: `config`
```config
ip nat type <NAT変換タイプ >
no ip nat type
```

### ip nat behavioral hairpinning
- mode: `config`
```config
ip nat behavioral hairpinning
no ip nat behavioral hairpinning
```

### command_6
- mode: `config`
```config
ip nat inside source list <NAT リスト番号 > [<変換前ポート：開始> < 変換前ポート：終了>] pool <pool 番号> [< 変
```

### command_7
- mode: `config`
```config
no ip nat inside source list <NAT リスト番号> [< 変換前ポート：開始> < 変換前ポート：終了>] pool <pool番号 > [<
```

### ip nat inside source list interface
- mode: `config`
```config
ip nat inside source list interface
```

### command_9
- mode: `config-if`
```config
ip nat inside source list <NAT リスト番号 > [<変換前ポート：開始 > <変換前ポート：終了 >] interface [<変換後ポー
```

### command_10
- mode: `config-if`
```config
no ip nat inside source list <NAT リスト番号> [< 変換前ポート：開始 > <変換前ポート：終了>] interface [< 変換後
```

### command_11
- mode: `config`
```config
ip nat inside source static <変換前アドレス > <変換後アドレス > [proto <プロトコル番号>] [max-sessions < セッショ
```

### command_12
- mode: `config`
```config
no ip nat inside source static <変換前アドレス > < 変換後アドレス > [proto < プロトコル番号 >] [max-sessions < セッ
```

### command_13
- mode: `config`
```config
ip nat inside source static-subnet <変換前ネットワークアドレス > <変換後ネットワークアドレス > < サブネットマ
```

### command_14
- mode: `config`
```config
no ip nat inside source static-subnet <変換前ネットワークアドレス > < 変換後ネットワークアドレス> <サブネット
```

### command_15
- mode: `config`
```config
ip nat inside destination static <変換前アドレス > [< 変換前ポート：開始 > <変換前ポート：終了>] < 変換後アドレ
```

### command_16
- mode: `config`
```config
no ip nat inside destination static <変換前アドレス > [<変換前ポート：開始> < 変換前ポート：終了>] < 変換後アド
```

### command_17
- mode: `config`
```config
ip nat inside destination static-subnet <変換前ネットワークアドレス > < 変換後ネットワークアドレス> <サブネッ
```

### command_18
- mode: `config`
```config
no ip nat inside destination static-subnet < 変換前ネットワークアドレス > < 変換後ネットワークアドレス > < サブ
```

### command_19
- mode: `config`
```config
ip nat outside source static <変換前アドレス > [< 変換前ポート：開始> < 変換前ポート：終了>] < 変換後アドレス
```

### command_20
- mode: `config`
```config
no ip nat outside source static <変換前アドレス > [< 変換前ポート：開始 > <変換前ポート：終了>] < 変換後アドレ
```

### command_21
- mode: `config`
```config
ip nat outside source static-subnet <変換前ネットワークアドレス > <変換後ネットワークアドレス> <サブネット
```

### command_22
- mode: `config`
```config
no ip nat outside source static-subnet <変換前ネットワークアドレス > <変換後ネットワークアドレス > < サブネッ
```

### command_23
- mode: `config`
```config
ip nat outside destination static < 変換前アドレス > < 変換後アドレス > [proto < プロトコル番号 >] [max-sessions <
```

### command_24
- mode: `config`
```config
no ip nat outside destination static <変換前アドレス > < 変換後アドレス > [proto < プロトコル番号 >] [max-sessions
```

### command_25
- mode: `config`
```config
ip nat outside destination static-subnet <変換前ネットワークアドレス > <変換後ネットワークアドレス > < サブネッ
```

### command_26
- mode: `config`
```config
no ip nat outside destination static-subnet <変換前ネットワークアドレス > <変換後ネットワークアドレス > <サブ
```

### command_27
- mode: `config`
```config
ip nat outside destination list <NAT リスト番号> [< 変換前ポート：開始 > <変換前ポート：終了>] pool <pool 番号>
```

### command_28
- mode: `config`
```config
no ip nat outside destination list <NAT リスト番号 > [<変換前ポート：開始> < 変換前ポート：終了>] pool <pool番
```

### command_29
- mode: `config`
```config
ip nat acl <NAT アクセスリスト番号> {any | < 送信元アドレス > <送信元ワイルドカードマスク >} {any | <宛先アド
```

### no ip nat acl <NAT アクセスリスト番号>
- mode: `config`
```config
no ip nat acl <NAT アクセスリスト番号>
```

### command_31
- mode: `config`
```config
ip nat acl <NAT アクセスリスト番号 > permit {in | out | reverse}
no ip nat acl <NAT アクセスリスト番号>
```

### command_32
- mode: `config`
```config
ip nat[vrf <VRF名>] translation finrst-timeout < タイムアウト時間>
no ip nat[vrf <VRF名>] translation finrst-timeout
```

### command_33
- mode: `config`
```config
ip nat[vrf <VRF名>] translation icmp-timeout < タイムアウト時間 >
no ip nat[vrf <VRF名>] translation icmp-timeout
```

### command_34
- mode: `config`
```config
ip nat[vrf <VRF名>] translation dns-timeout <timeout 時間>
no ip nat[vrf <VRF名>] translation dns-timeout
```

### command_35
- mode: `config`
```config
ip nat[vrf <VRF名>] translation syn-timeout < タイムアウト時間 >
no ip nat [vrf <VRF名>] translation syn-timeout
```

### command_36
- mode: `config`
```config
ip nat[vrf <VRF名>] translation tcp-timeout < タイムアウト時間 >
no ip nat[vrf <VRF名>] translation tcp-timeout
```

### command_37
- mode: `config`
```config
ip nat[vrf <VRF名>] translation udp-timeout < タイムアウト時間>[udp-bidirectional-timeout <bidirectional-timeout 時
```

### no ip nat[vrf <VRF名>] translation udp-timeout
- mode: `config`
```config
no ip nat[vrf <VRF名>] translation udp-timeout
```

### command_39
- mode: `config`
```config
ip nat[vrf <VRF名>] translation timeout < タイムアウト時間 >
no ip nat[vrf <VRF名>] translation timeout
```

### command_40
- mode: `config`
```config
ip nat[vrf <VRF 名 >] wellknown <id> < ポート番号：開始> < ポート番号：終了 > <on | off>
no ip nat[vrf <VRF 名 >] wellknown <id>
```

### command_41
- mode: `config`
```config
ip nat [vrf <VRF 名 >] default action <pass | reject>
no ip nat [vrf <VRF 名 >] default action
```

### ip nat reserved-sessions < セッション数>
- mode: `config`
```config
ip nat reserved-sessions < セッション数>
no ip nat reserved-sessions < セッション数>
```

### ip nat port-sharing <enable|disable>
- mode: `config`
```config
ip nat port-sharing <enable|disable>
no ip nat port-sharing [<enable|disable>]
```

### ip nat tftp-alg {enable|disable}
- mode: `config`
```config
ip nat tftp-alg {enable|disable}
no ip nat tftp-alg [enable|disable]
```

### ip nat logging {enable|disable}
- mode: `config`
```config
ip nat logging {enable|disable}
no ip nat logging [enable|disable]
```

### ip nat table logging {enable|disable}
- mode: `config`
```config
ip nat table logging {enable|disable}
no ip nat table logging [enable|disable]
```

### command_47
- mode: `config`
```config
ip nat [vrf <VRF名>] max-sessions {<セッション数1> [per-address <セッション数2>] | per-address <セッション数2>}
no ip nat [vrf <VRF名>] max-sessions
```

