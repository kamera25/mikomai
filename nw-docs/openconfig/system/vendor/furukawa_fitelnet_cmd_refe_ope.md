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
- configure
- disable
- enable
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

### configure terminal
- mode: `config`
```config
configure terminal
```

### disable [< ユーザレベル >]
- mode: `config`
```config
disable [< ユーザレベル >]
```

### enable [< ユーザレベル >]
- mode: `config`
```config
enable [< ユーザレベル >]
```

### exit
- mode: `config`
```config
exit
```

### end
- mode: `config`
```config
end
```

### help
- mode: `config`
```config
help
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

### clear sntp statistics
- mode: `config`
```config
clear sntp statistics
```

### command_11
- mode: `config`
```config
date <hh:mm:ss> {<day> <month> | <month> <day>} <year>
calendar set <hh:mm:ss> {<day> <month> | <month> <day>} <year>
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

### password enable [level < ユーザレベル >] < パスワード >
- mode: `config`
```config
password enable [level < ユーザレベル >] < パスワード >
no password enable level < ユーザレベル >
```

### password login < パスワード > [sha512]
- mode: `config`
```config
password login < パスワード > [sha512]
```

### tty-echo on
- mode: `config`
```config
tty-echo on
no tty-echo
```

### show tty-echo
- mode: `exec`
```config
show tty-echo
```

### prompt timestamp {msec | sec}
- mode: `config`
```config
prompt timestamp {msec | sec}
no prompt timestamp
```

### command_22
- mode: `config`
```config
telnet <TELNET サーバ > [/ipv4 | /ipv6 | /vrf <VRF名 >] [-s <送信元アドレス >] [-p <宛先ポート番号 >]
```

### command_23
- mode: `config`
```config
clear known-hosts-pubkey < ホスト > [< 固有鍵種類>] [moff]
```

### clear crypto key authorized-keys < キー ID> [moff]
- mode: `config`
```config
clear crypto key authorized-keys < キー ID> [moff]
```

### command_25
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

### disconnect ssh <SSH コネクション ID> [moff]
- mode: `config`
```config
disconnect ssh <SSH コネクション ID> [moff]
```

### command_29
- mode: `config`
```config
scp < コピー元ファイル名 > < コピー先ファイル名> [-s < 送信元アドレス >] [{/ipv4 | /ipv6}] [port < ポート番号>]
```

### command_30
- mode: `config`
```config
sftp <SFTP サーバ > [-s < 送信元アドレス >] [{/ipv4 | /ipv6}] [port < ポート番号 >]
```

### command_31
- mode: `config`
```config
ssh [-l < ユーザ名>] [-c < 暗号化アルゴリズム >] [-p < 宛先ポート番号>] <SSH サーバ >[-v2] [-s < 送信元アドレス
```

### command_32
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

### command_38
- mode: `config`
```config
ftp <FTP サーバ > [-s < 送信元アドレス >] [/ipv4 | /ipv6 | /vrf <VRF 名 >]
```

### command_39
- mode: `config`
```config
clear ip name-server resolver-cache [domain < ドメイン名 >] [moff]
```

### clear ip name-server server statistics
- mode: `config`
```config
clear ip name-server server statistics
```

### command_41
- mode: `config`
```config
renew ip name-server resolver-cache [domain < ドメイン名 >] [moff]
```

### clear dns server statistics
- mode: `config`
```config
clear dns server statistics
```

### command_43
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

### background-refresh [moff]
- mode: `config`
```config
background-refresh [moff]
```

### clear background-refresh
- mode: `config`
```config
clear background-refresh
```

### clear candidate-config
- mode: `config`
```config
clear candidate-config
clear working.cfg [moff]
```

### command_54
- mode: `config`
```config
commit [{< ファイル名 > | ftp://< ユーザ名 >[:< パスワード >]@<FTP サーバ >/< ファイル名 >[#<送信元アドレス >]
```

### command_55
- mode: `config`
```config
discard [{< ファイル名> | ftp://< ユーザ名 >[:< パスワード >]@<FTP サーバ >/< ファイル名 >[#<送信元アドレス >]
```

### command_56
- mode: `config`
```config
load [{< ファイル名 > | ftp://< ユーザ名 >[:< パスワード >]@<FTP サーバ >/< ファイル名 >[#< 送信元アドレス>]
```

### rollback <保存番号 > [moff]
- mode: `config`
```config
rollback <保存番号 > [moff]
```

### rollback-config clear
- mode: `config`
```config
rollback-config clear
```

### rollback-config start
- mode: `config`
```config
rollback-config start
```

### command_60
- mode: `config`
```config
save [{moff | < ファイル名> [moff] | ftp://< ユーザ名>[:< パスワード >]@<FTP サーバ >/< ファイル名>[#< 送信元ア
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

### boot configuration < ファイル名> [moff]
- mode: `config`
```config
boot configuration < ファイル名> [moff]
```

### show candidate-config [no-password | < モード名 >]
- mode: `exec`
```config
show candidate-config [no-password | < モード名 >]
show working.cfg [no-password | < モード名>]
```

### show file configuration <設定情報ファイル名>
- mode: `exec`
```config
show file configuration <設定情報ファイル名>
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

### wait-refresh
- mode: `config`
```config
wait-refresh
```

### import equipment-info < ファイル名 > [moff]
- mode: `config`
```config
import equipment-info < ファイル名 > [moff]
```

### export equipment-info < ファイル名> [moff]
- mode: `config`
```config
export equipment-info < ファイル名> [moff]
```

### verify working.cfg
- mode: `config`
```config
verify working.cfg
```

### mount usb <USB ポート番号>
- mode: `config`
```config
mount usb <USB ポート番号>
```

### show mount
- mode: `exec`
```config
show mount
```

### umount usb <USB ポート番号> [force]
- mode: `config`
```config
umount usb <USB ポート番号> [force]
```

### clear line <端末名 > [force] [moff]
- mode: `config`
```config
clear line <端末名 > [force] [moff]
```

### command_77
- mode: `config`
```config
reset [<設定ファイル名>] [rollback-config [ タイマー値 ] ] [event < アクションタグ名 >] [moff]
reset { factory-default | clear | other-side [ update < ファームウェアファイル> [force] ] [ event < アクションタグ名>
```

### boot-set other-side
- mode: `config`
```config
boot-set other-side
no boot-set other-side
100
```

### extract-firmware < ファイル名 > [force] [moff]
- mode: `config`
```config
extract-firmware < ファイル名 > [force] [moff]
```

### update [passive] [moff]
- mode: `config`
```config
update [passive] [moff]
```

