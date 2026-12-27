---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: acl
category: configuration
command_type: configure
openconfig_paths:
- /acl
yang_modules:
- acl/openconfig-acl.yang
- acl/openconfig-icmpv4-types.yang
- acl/openconfig-icmpv6-types.yang
- acl/openconfig-packet-match-types.yang
- acl/openconfig-packet-match.yang
parent_index: openconfig/acl/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- acl
- furukawa_fitelnet
- access-list
- filter
- permit
- deny
- firewall
- furukawa
- fitelnet
- access
- control
- lists
- cmd
- refe
- config
- wildcard>]}
- name>}
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# Furukawa Fitelnet Access Control Lists (ACL) (cmd refe config)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 45, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### wildcard>]}
- mode: `config`
```config
wildcard>]}
no access-list <IPv4 標準アクセスリスト番号>
access-list <IPv4 標準アクセスリスト番号> { spi | permit | deny | permit-log | deny-log }{ any | <src-address> [<src-
375
```

### name>}
- mode: `config`
```config
name>}
access-list <IPv4 拡張アクセスリスト番号> {spi | permit | deny | permit-log | deny-log} {<protocol-number> | <protocol-
{ any | host <src-address> | <src-address> <src-wildcard>| fqdn-list <fqdn-list番号> | dynamic { dhcp port-channel <
```

### command_3
- mode: `config`
```config
access-list <IPv6 標準アクセスリスト番号 > {spi | permit | deny| permit-log | deny-log}{any | <src-prefix>}
no access-list <IPv6 標準アクセスリスト番号>
380
```

### command_4
- mode: `config`
```config
access-list <IPv6 拡張アクセスリスト番号 > {spi | permit | deny | permit-log | deny-log} {<nextheader-number> |
```

### command_5
- mode: `config`
```config
access-list <アクセスリスト番号> {permit | deny}{any | broadcast | multicast | <src_mac>} {any | broadcast | multicast |
```

### access-list < アクセスリスト番号> description < 説明>
- mode: `config`
```config
access-list < アクセスリスト番号> description < 説明>
no access-list < アクセスリスト番号> [description [<説明 >]]
```

### access-list log limit < ログ出力レート >
- mode: `config`
```config
access-list log limit < ログ出力レート >
no access-list log limit [ < ログ出力レート > ]
```

### ip access-list {standard | extended} < アクセスリスト名>
- mode: `config`
```config
ip access-list {standard | extended} < アクセスリスト名>
no ip access-list {standard | extended} < アクセスリスト名>
```

### command_9
- mode: `config`
```config
ipv6 access-list {standard | extended} < アクセスリスト名>
no ipv6 access-list {standard | extended} < アクセスリスト名 >
```

### command_10
- mode: `config`
```config
entry < シーケンス番号> {spi | permit | deny } {any | <src-address> [<src-wildcard>]}
no entry < シーケンス番号 >
388
```

### command_11
- mode: `config`
```config
entry < シーケンス番号> {spi | permit | deny} {<protocol-number> | <protocol-name>}
{any | host <src-address> | <src-address> <src-wildcard> | fqdn-list <fqdn-list番号> | dynamic { dhcp port-channel <
```

### command_12
- mode: `config`
```config
entry < シーケンス番号> {spi | permit | deny} {any | <src-prefix>}
no entry < シーケンス番号 >
```

### command_13
- mode: `config`
```config
entry < シーケンス番号> {spi | permit | deny} {<nextheader-number> | <nextheader-name>}
{ any | <src-prefix> | fqdn-list <fqdn-list番号 >
| dynamic { map-46pp port-channel < ポートチャネル番号> | ra port-channel < ポートチャネル番号> | dhcp {
port-channel < ポートチャネル番号> | tunnel < トンネルインタフェース番号> } }
| dynamic-prefix {ra port-channel < ポートチャネル番号> | dhcp { port-channel < ポートチャネル番号 > | tunnel
```

### fqdn-list <fqdn-list番号> <FQDN>
- mode: `config`
```config
fqdn-list <fqdn-list番号> <FQDN>
no fqdn-list <fqdn-list番号> [<FQDN>]
```

### command_15
- mode: `config`
```config
ip access-group {< アクセスリスト番号 > | < アクセスリスト名>} {in | out} [< シーケンス番号>] [count]
no ip access-group {< アクセスリスト番号> | < アクセスリスト名>} {in | out}
```

### command_16
- mode: `config`
```config
ipv6 access-group {< アクセスリスト番号> | < アクセスリスト名>} {in | out} [< シーケンス番号 >] [count]
no ipv6 access-group {< アクセスリスト番号 > | < アクセスリスト名 >} {in | out}
401
```

### command_17
- mode: `config`
```config
mac access-group < アクセスリスト番号> { in | out } [ < シーケンス番号 > ] [ count ]
no mac access-group < アクセスリスト番号 > { in | out }
```

### ip access-group default spi
- mode: `config`
```config
ip access-group default spi
no ip access-group default spi
```

### ipv6 access-group default spi
- mode: `config`
```config
ipv6 access-group default spi
no ipv6 access-group default spi
```

### ip access-group spi ftp-data enable
- mode: `config`
```config
ip access-group spi ftp-data enable
no ip access-group spi ftp-data enable
```

### ipv6 access-group spi ftp-data enable
- mode: `config`
```config
ipv6 access-group spi ftp-data enable
no ipv6 access-group spi ftp-data enable
```

### command_22
- mode: `config`
```config
ip access-group spi timeout [tcp-syn <SYN無通信監視時間>] [tcp-fin <FIN無通信監視時間 >] [tcp-idle <TCP無通信
```

### command_23
- mode: `config`
```config
ipv6 access-group spi timeout [tcp-syn <SYN無通信監視時間>] [tcp-fin <FIN無通信監視時間 >] [tcp-idle <TCP無通
```

### ip spi entry tcp-syn-timeout <無通信監視時間 >
- mode: `config`
```config
ip spi entry tcp-syn-timeout <無通信監視時間 >
no ip spi entry tcp-syn-timeout [<無通信監視時間 >]
```

### ipv6 spi entry tcp-syn-timeout <無通信監視時間>
- mode: `config`
```config
ipv6 spi entry tcp-syn-timeout <無通信監視時間>
no ipv6 spi entry tcp-syn-timeout [<無通信監視時間>]
```

### ip spi entry tcp-fin-timeout <無通信監視時間>
- mode: `config`
```config
ip spi entry tcp-fin-timeout <無通信監視時間>
no ip spi entry tcp-fin-timeout [<無通信監視時間 >]
411
```

### ipv6 spi entry tcp-fin-timeout <無通信監視時間 >
- mode: `config`
```config
ipv6 spi entry tcp-fin-timeout <無通信監視時間 >
no ipv6 spi entry tcp-fin-timeout [<無通信監視時間>]
```

### ip spi entry tcp-idle-timeout <無通信監視時間 >
- mode: `config`
```config
ip spi entry tcp-idle-timeout <無通信監視時間 >
no ip spi entry tcp-idle-timeout [<無通信監視時間 >]
```

### ipv6 spi entry tcp-idle-timeout <無通信監視時間 >
- mode: `config`
```config
ipv6 spi entry tcp-idle-timeout <無通信監視時間 >
no ipv6 spi entry tcp-idle-timeout [<無通信監視時間>]
413
```

### command_30
- mode: `config`
```config
ip spi entry udp-idle-timeout <無通信監視時間 > [udp-bidirectional-timeout < 双方向無通信監視時間 >]
no ip spi entry udp-idle-timeout [<無通信監視時間>] [udp-bidirectional-timeout [< 双方向無通信監視時間 >]]
```

### command_31
- mode: `config`
```config
ipv6 spi entry udp-idle-timeout <無通信監視時間> [udp-bidirectional-timeout < 双方向無通信監視時間 >]
no ipv6 spi entry udp-idle-timeout [<無通信監視時間>] [udp-bidirectional-timeout [< 双方向無通信監視時間 >]]
```

### ip spi entry icmp-timeout <無通信監視時間>
- mode: `config`
```config
ip spi entry icmp-timeout <無通信監視時間>
no ip spi entry icmp-timeout [<無通信監視時間>]
```

### ipv6 spi entry icmp-timeout <無通信監視時間 >
- mode: `config`
```config
ipv6 spi entry icmp-timeout <無通信監視時間 >
no ipv6 spi entry icmp-timeout [<無通信監視時間 >]
```

### ip spi entry dns-timeout <無通信監視時間 >
- mode: `config`
```config
ip spi entry dns-timeout <無通信監視時間 >
no ip spi entry dns-timeout [<無通信監視時間>]
```

### ipv6 spi entry dns-timeout <無通信監視時間>
- mode: `config`
```config
ipv6 spi entry dns-timeout <無通信監視時間>
no ipv6 spi entry dns-timeout [<無通信監視時間>]
```

### ip spi entry others-timeout <無通信監視時間>
- mode: `config`
```config
ip spi entry others-timeout <無通信監視時間>
no ip spi entry others-timeout [<無通信監視時間 >]
418
```

### ipv6 spi entry others-timeout <無通信監視時間 >
- mode: `config`
```config
ipv6 spi entry others-timeout <無通信監視時間 >
no ipv6 spi entry others-timeout [<無通信監視時間>]
```

### ext-base filter <allowlist番号> enable
- mode: `config`
```config
ext-base filter <allowlist番号> enable
no ext-base filter <allowlist番号 > enable
```

### command_39
- mode: `config`
```config
ext-base filter <allowlist番号> destination <IPv4 アドレス >
no ext-base filter <allowlist番号 > destination <IPv4 アドレス >
```

### ext-base ip access-group < アクセスリスト番号 > in
- mode: `config`
```config
ext-base ip access-group < アクセスリスト番号 > in
no ext-base ip access-group < アクセスリスト番号> in
```

### command_41
- mode: `config`
```config
aaa authentication macfilter <認証方式名> group < 認証グループ名>
no aaa authentication macfilter <認証方式名> [group < 認証グループ名>]
```

### macfilter authentication list <認証方式名>
- mode: `config`
```config
macfilter authentication list <認証方式名>
no macfilter authentication list [<認証方式名>]
424
```

### macfilter ignore multicast
- mode: `config`
```config
macfilter ignore multicast
no macfilter ignore multicast
```

### macfilter ignore broadcast
- mode: `config`
```config
macfilter ignore broadcast
no macfilter ignore broadcast
```

### macfilter logging enable
- mode: `config`
```config
macfilter logging enable
no macfilter logging enable
```

