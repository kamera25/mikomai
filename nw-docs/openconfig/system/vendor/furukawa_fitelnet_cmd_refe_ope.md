---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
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
- ope
- show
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

# Furukawa Fitelnet System Configuration & Operations (cmd refe ope)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show privilege
- mode: `exec`
```config
show privilege
```

### show command-log [last-messages] [reverse]
- mode: `exec`
```config
show command-log [last-messages] [reverse]
```

### show alias
- mode: `exec`
```config
show alias
```

### show date
- mode: `exec`
```config
show date
show calendar
```

### show ntp
- mode: `exec`
```config
show ntp
```

### ntp server xxx.xxx.xxx.xxx
- mode: `config`
```config
ntp server xxx.xxx.xxx.xxx
ntp vrf vrf-A server yyy.yyy.yyy.yyy
ntp source loopback 1
```

### show ntp status
- mode: `exec`
```config
show ntp status
```

### show sntp statistics
- mode: `exec`
```config
show sntp statistics
```

### show uptime
- mode: `exec`
```config
show uptime
```

### show tty-echo
- mode: `exec`
```config
show tty-echo
```

### command_11
- mode: `config`
```config
crypto key authorized-keys < キーID> [< 公開鍵ファイルパス > [moff]]
```

### crypto key generate <固有鍵種類> [moff]
- mode: `config`
```config
crypto key generate <固有鍵種類> [moff]
```

### crypto key zeroize <固有鍵種類 > [moff]
- mode: `config`
```config
crypto key zeroize <固有鍵種類 > [moff]
```

### command_14
- mode: `exec`
```config
show crypto key {mypubkey | fingerprint} [<固有鍵種類>]
```

### show crypto key authorized-keys
- mode: `exec`
```config
show crypto key authorized-keys
```

### show ip known-hosts-pubkey < ホスト名> [< 固有鍵種類 >]
- mode: `exec`
```config
show ip known-hosts-pubkey < ホスト名> [< 固有鍵種類 >]
```

### show ip ssh
- mode: `exec`
```config
show ip ssh
```

### show ssh
- mode: `exec`
```config
show ssh
```

### show ssh statistics
- mode: `exec`
```config
show ssh statistics
```

### command_20
- mode: `exec`
```config
show ip name-server resolver-cache [domain < ドメイン名>]
```

### show ip name-server statistics
- mode: `exec`
```config
show ip name-server statistics
```

### show dns server statistics
- mode: `exec`
```config
show dns server statistics
```

### show accounting
- mode: `exec`
```config
show accounting
```

### show authentication
- mode: `exec`
```config
show authentication
```

### show radius
- mode: `exec`
```config
show radius
```

### show tacacs+
- mode: `exec`
```config
show tacacs+
```

### show users
- mode: `exec`
```config
show users
```

### command_28
- mode: `config`
```config
save [{moff | < ファイル名> [moff] | ftp://< ユーザ名>[:< パスワード >]@<FTP サーバ >/< ファイル名>[#< 送信元ア
```

### save ok?[y/N]:yes
- mode: `config`
```config
save ok?[y/N]:yes
```

### show background-refresh
- mode: `exec`
```config
show background-refresh
```

### show boot
- mode: `exec`
```config
show boot
```

### show candidate-config [no-password | < モード名 >]
- mode: `exec`
```config
show candidate-config [no-password | < モード名 >]
show working.cfg [no-password | < モード名>]
```

### snmp-server community public
- mode: `config`
```config
snmp-server community public
snmp-server enable traps
```

### logging level informational
- mode: `config`
```config
logging level informational
logging host xxx.xxx.xxx.xxx
ntp server xxx.xxx.xxx.xxx
```

### hostname FITELnet
- mode: `config`
```config
hostname FITELnet
```

### show file configuration <設定情報ファイル名>
- mode: `exec`
```config
show file configuration <設定情報ファイル名>
```

### hostname host01
- mode: `config`
```config
hostname host01
```

### show currentcfg [no-password | < モード名 >]
- mode: `exec`
```config
show currentcfg [no-password | < モード名 >]
show running.cfg [no-password | < モード名>]
```

### show startup-config
- mode: `exec`
```config
show startup-config
show boot.cfg
```

### show timestamp working.cfg
- mode: `exec`
```config
show timestamp working.cfg
```

### show mount
- mode: `exec`
```config
show mount
```

### show file firmware [difference] < ファイル名>
- mode: `exec`
```config
show file firmware [difference] < ファイル名>
```

### show version
- mode: `exec`
```config
show version
```

### show reset-update
- mode: `exec`
```config
show reset-update
```

### show buffer [detail]
- mode: `exec`
```config
show buffer [detail]
```

### show network-stack buffer
- mode: `exec`
```config
show network-stack buffer
```

### show processes cpu [sorted[5sec|1min|5min]]
- mode: `exec`
```config
show processes cpu [sorted[5sec|1min|5min]]
```

### command_48
- mode: `exec`
```config
show processes memory [sorted [mem | real | virt | peak]]
```

### show hosts
- mode: `exec`
```config
show hosts
```

### command_50
- mode: `exec`
```config
show environment [{equipment|port-module|everything }]
```

### show nsm {nhid | rtexpid} summary
- mode: `exec`
```config
show nsm {nhid | rtexpid} summary
```

### command_52
- mode: `exec`
```config
show tech-support [{qos | no-route | install | mainte | mainte-ipv6 | no-detail}] [{< ファイル名 > | ftp://< ユーザ名>[:< パ
```

### command_53
- mode: `exec`
```config
show report-all [{qos | no-route | install | mainte | mainte-ipv6 | no-detail}] [{< ファイル名 > | ftp://< ユーザ名 >[:< パス
```

### show led
- mode: `exec`
```config
show led
```

### show factory-default status
- mode: `exec`
```config
show factory-default status
```

### show fan status
- mode: `exec`
```config
show fan status
```

### show boot-back
- mode: `exec`
```config
show boot-back
```

### show transceiver properties
- mode: `exec`
```config
show transceiver properties
```

### show dp configuration
- mode: `exec`
```config
show dp configuration
```

### show pre-config status
- mode: `exec`
```config
show pre-config status
```

### show operation command configuration
- mode: `exec`
```config
show operation command configuration
```

### command_62
- mode: `exec`
```config
show ngn [{agent [< エントリ番号 >] | call [{agent < エントリ番号 > | remote {< 電話番号 > | sip-profile [< プロファイル
```

### command_63
- mode: `exec`
```config
show ngn account [{agent [< エントリ番号>] | remote [{< 電話番号> | sip-profile < プロファイル名>}]}]
```

### show ngn radius [<認証グループ名 >]
- mode: `exec`
```config
show ngn radius [<認証グループ名 >]
```

### command_65
- mode: `exec`
```config
show ngn statistics [{global | agent < エントリ番号 >}]
```

### command_66
- mode: `exec`
```config
show traffic-manager network dataconnect [< セッション番号>]
```

### queue express limit 10 (10 packets)
- mode: `config`
```config
queue express limit 10 (10 packets)
queue besteffort limit base 1 (61 packets)
```

### queue normal 0 limit base 1 (49 packets)
- mode: `config`
```config
queue normal 0 limit base 1 (49 packets)
queue normal 1 limit base 2 (97 packets)
queue express limit 32 (32 packets)
queue besteffort limit 10 (10 packets)
```

### queue normal 0 rate weight 10
- mode: `config`
```config
queue normal 0 rate weight 10
queue normal 1 rate weight 20
```

### command_70
- mode: `exec`
```config
show traffic-manager network dataconnect statistics [< セッション番号>]
```

### show snmp
- mode: `exec`
```config
show snmp
```

### SNMP Logging: disabled
- mode: `config`
```config
SNMP Logging: disabled
```

### show snmp smux [{peer | tree}]
- mode: `exec`
```config
show snmp smux [{peer | tree}]
```

### show snmp system
- mode: `exec`
```config
show snmp system
```

### show snmp engine-id
- mode: `exec`
```config
show snmp engine-id
```

### show snmp group
- mode: `exec`
```config
show snmp group
```

### show snmp user
- mode: `exec`
```config
show snmp user
```

### show snmp view
- mode: `exec`
```config
show snmp view
```

### logging buffer last-
- mode: `config`
```config
logging buffer last-
```

### logging syslog last-
- mode: `config`
```config
logging syslog last-
```

