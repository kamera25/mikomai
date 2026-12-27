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
- privilege
- configure
- disable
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

### command_2
- mode: `config`
```config
privilege {exec | configure | < コマンドモード移行コマンド名>} [all] {level < コマンドレベル> <コマンド名> | reset}
no privilege {exec | configure | < コマンドモード移行コマンド名>} [all] level < コマンドレベル> <コマンド名>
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

### alias < エイリアス名> < コマンド >
- mode: `config`
```config
alias < エイリアス名> < コマンド >
no alias < エイリアス名>
```

### command_10
- mode: `config`
```config
clock summer-time < ゾーン名 > recurring [<開始週> < 開始曜日> < 開始月 1> <開始時刻1> < 終了週 > <終了曜日
```

### command_11
- mode: `config`
```config
clock timezone < タイムゾーン名 > <hours-offset>:<minutes-offset>
no clock timezone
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

### command_14
- mode: `config-if`
```config
ntp [vrf <VRF 名 >] server <NTP サーバ > [linklocal-interface < インタフェース名 1> <インタフェース番号1＞]
```

### command_15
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

### command_19
- mode: `config`
```config
sntp server dhcp <DHCP クライアントインタフェース > [version <NTP バージョン >] [source < 送信元インタフェー
```

### line {console | telnet}
- mode: `config`
```config
line {console | telnet}
no line {console | telnet}
```

### exec-timeout <自動ログアウト時間>
- mode: `config`
```config
exec-timeout <自動ログアウト時間>
no exec-timeout
```

### login authentication {enable | oldstyle}
- mode: `config`
```config
login authentication {enable | oldstyle}
no login authentication
```

### command_23
- mode: `config`
```config
password {< パスワード > [sha512]|< 暗号化キー > < 暗号化されたパスワード >}
no password
```

### prompt timestamp {msec | sec}
- mode: `config`
```config
prompt timestamp {msec | sec}
no prompt timestamp [msec | sec]
```

### speed <9600|115200>
- mode: `config`
```config
speed <9600|115200>
no speed [9600|115200]
```

### command_26
- mode: `config`
```config
telnet-server [vrf <VRF名 >] access-class < アクセスリスト番号>
no telnet-server [vrf <VRF名>] access-class < アクセスリスト番号 >
```

### telnet-server shutdown
- mode: `config`
```config
telnet-server shutdown
no telnet-server shutdown
```

### telnet-server vrf <VRF名> no-shutdown
- mode: `config`
```config
telnet-server vrf <VRF名> no-shutdown
no telnet-server vrf <VRF名> no-shutdown
```

### ip ssh authentication-retries < リトライ回数 >
- mode: `config`
```config
ip ssh authentication-retries < リトライ回数 >
no ip ssh authentication-retries
```

### ip ssh [vrf <VRF名>] port < ポート番号 >
- mode: `config`
```config
ip ssh [vrf <VRF名>] port < ポート番号 >
no ip ssh [vrf <VRF名 >] port [< ポート番号 >]
```

### ip ssh time-out <認証可能時間>
- mode: `config`
```config
ip ssh time-out <認証可能時間>
no ip ssh time-out
```

### ip scp server {enable|disable}
- mode: `config`
```config
ip scp server {enable|disable}
no ip scp server [{enable|disalbe}]
```

### ip sftp server {enable|disable}
- mode: `config`
```config
ip sftp server {enable|disable}
no ip sftp server [{enable|disalbe}]
```

### ssh-server vrf <VRF名 > no-shutdown
- mode: `config`
```config
ssh-server vrf <VRF名 > no-shutdown
no ssh-server vrf <VRF名> no-shutdown
```

### command_35
- mode: `config`
```config
ssh-server [vrf <VRF名>] access-class < アクセスリスト番号>
no ssh-server [vrf <VRF名 >] access-class < アクセスリスト番号>
```

### ssh-server version 2
- mode: `config`
```config
ssh-server version 2
no ssh-server version 2
```

### ssh-server allowusers < ユーザ名>
- mode: `config`
```config
ssh-server allowusers < ユーザ名>
no ssh-server allowusers < ユーザ名 >
```

### ssh-server shutdown
- mode: `config`
```config
ssh-server shutdown
no ssh-server shutdown
```

### command_39
- mode: `config`
```config
ssh-server authentication method {password | pubkey | pubkey-password}
no ssh-server authentication method [{password | pubkey | pubkey-password}]
```

### command_40
- mode: `config`
```config
ssh-server authuser < ユーザ名> authkey < キー ID> [< キー ID>...]
no ssh-server authuser < ユーザ名> [authkey < キー ID> [< キー ID>...]]
```

### ssh-server old-algorithms {enable|disable}
- mode: `config`
```config
ssh-server old-algorithms {enable|disable}
no ssh-server old-algorithms [enable|disable]
```

### command_42
- mode: `config`
```config
ssh-server control-persist session-timeout < タイムアウト時間>
no ssh-server control-persist session-timeout [ < タイムアウト時間> ]
```

### command_43
- mode: `config`
```config
ftp-server [vrf <VRF名>] access-class < アクセスリスト番号 >
no ftp-server [vrf <VRF名>] access-class < アクセスリスト番号>
```

### ftp-server exec-timeout < タイムアウト時間 >
- mode: `config`
```config
ftp-server exec-timeout < タイムアウト時間 >
no ftp-server exec-timeout
```

### ftp-server shutdown
- mode: `config`
```config
ftp-server shutdown
no ftp-server shutdown
```

### ftp-server vrf <VRF名> no-shutdown
- mode: `config`
```config
ftp-server vrf <VRF名> no-shutdown
no ftp-server vrf <VRF名 > no-shutdown
```

### ftp-server allowusers < ユーザ名 >
- mode: `config`
```config
ftp-server allowusers < ユーザ名 >
no ftp-server allowusers < ユーザ名>
```

### ntp-server [vrf <VRF名 >] enable [<stratum>]
- mode: `config`
```config
ntp-server [vrf <VRF名 >] enable [<stratum>]
no ntp-server [vrf <VRF名>] enable [<stratum>]
```

### command_49
- mode: `config-if`
```config
ip name-server <DNS サーバ > [source-interface < インタフェース名 > < インタフェース番号>]
no ip name-server <DNS サーバ > [source-interface < インタフェース名> < インタフェース番号>]
```

### command_50
- mode: `config-if`
```config
ip name-server source-interface < インタフェース名> < インタフェース番号 >
no ip name-server source-interface
```

### ip name-server cache query-interval <再送信時間 >
- mode: `config`
```config
ip name-server cache query-interval <再送信時間 >
no ip name-server cache query-interval [<再送信時間 >]
```

### ip name-server cache retry-interval <再送信時間>
- mode: `config`
```config
ip name-server cache retry-interval <再送信時間>
no ip name-server cache retry-interval [<再送信時間 >]
```

### command_53
- mode: `config`
```config
ip name-server retry <再送回数 > timeout < タイムアウト時間 >
no ip name-server retry [<再送回数 > timeout < タイムアウト時間 >]
```

### dns-server {ip | ipv6} enable
- mode: `config`
```config
dns-server {ip | ipv6} enable
no dns-server {ip | ipv6} enable
```

### dns-server access-class < アクセスリスト番号 >
- mode: `config`
```config
dns-server access-class < アクセスリスト番号 >
no dns-server access-class < アクセスリスト番号>
```

### command_56
- mode: `config`
```config
proxydns domain < エントリ番号> <QTYPE値 > < ドメイン名 > <送信元ネットワーク / プレフィックス長> {reject
| static < プライマリ DNS サーバ IP アドレス > [< セカンダリ DNS サーバ IP アドレス >] | ipcp tunnel <tunnel インタ
```

### command_57
- mode: `config`
```config
proxydns address <エントリ番号> <逆引き対象アドレス / プレフィックス長> {reject | static < プライマリ DNS サー
```

### proxydns response-timeout < タイムアウト時間>
- mode: `config`
```config
proxydns response-timeout < タイムアウト時間>
no proxydns response-timeout < タイムアウト時間 >
```

### command_59
- mode: `config`
```config
aaa authentication enable default {<認証方式>| password { < パスワード >| <暗号化キー > < 暗号化されたパスワード >} }
no aaa authentication enable default
```

### command_60
- mode: `config`
```config
aaa authentication login {< ユーザ名> | default} < 認証方式>
no aaa authentication login {< ユーザ名> | default}
```

### aaa authentication login-prompt < プロンプト文字列>
- mode: `config`
```config
aaa authentication login-prompt < プロンプト文字列>
no aaa authentication login-prompt
```

### aaa authentication password-prompt < プロンプト文字列>
- mode: `config`
```config
aaa authentication password-prompt < プロンプト文字列>
no aaa authentication password-prompt
```

### command_63
- mode: `config`
```config
aaa authentication server-fail-message < メッセージ文字列 >
no aaa authentication server-fail-message
```

### command_64
- mode: `config`
```config
aaa authentication suppress-log {type <認証ログ > | auth-method <認証方式> | username < ユーザ名 > | line console}
no aaa authentication suppress-log {type | auth-method <認証方式> | username < ユーザ名 > | line console}
```

### command_65
- mode: `config`
```config
aaa authorization commands < コマンドレベル > {< ユーザ名 > | default} <許可方式>
no aaa authorization commands < コマンドレベル > {< ユーザ名> | default}
```

### no aaa authorization config-commands
- mode: `config`
```config
no aaa authorization config-commands
aaa authorization config-commands
101
```

### command_67
- mode: `config`
```config
aaa authorization exec {< ユーザ名> | default} < 許可方式 >
no aaa authorization exec {< ユーザ名 > | default}
```

### user session-limit <最大セッション数>
- mode: `config`
```config
user session-limit <最大セッション数>
no user session-limit
```

### command_69
- mode: `config`
```config
username < ユーザ名 > [privilege < ユーザレベル >] password {< パスワード > [sha512]|< 暗号化キー > < 暗号化され
```

### command_70
- mode: `config`
```config
authorization {exec | commands < コマンドレベル >} {< ユーザ名 > | default} <許可方式>
no authorization {exec | commands < コマンドレベル >} {< ユーザ名> | default}
```

### command_71
- mode: `config`
```config
radius-server host <RADIUS サーバ > [auth-port <UDP ポート番号 >] key <共有暗号キー>
no radius-server host <RADIUS サーバ >
```

### radius-server retransmit-count < リクエスト再送回数>
- mode: `config`
```config
radius-server retransmit-count < リクエスト再送回数>
no radius-server retransmit-count
106
```

### command_73
- mode: `config-if`
```config
radius-server source-interface < インタフェース名> < インタフェース番号 >
no radius-server source-interface
```

### radius-server timeout < タイムアウト時間 >
- mode: `config`
```config
radius-server timeout < タイムアウト時間 >
no radius-server timeout
```

### radius-server attribute message-authenticator
- mode: `config`
```config
radius-server attribute message-authenticator
no radius-server attribute message-authenticator
```

### command_76
- mode: `config`
```config
tacacs-server host <TACACS+サーバ> [port <TCPポート番号>] [timeout <タイムアウト時間>] [key <共有暗号キー>]
no tacacs-server host <TACACS+ サーバ > [port <TCP ポート番号 >] [timeout < タイムアウト時間 >] [key <共有暗号
```

### tacacs-server key <共有暗号キー >
- mode: `config`
```config
tacacs-server key <共有暗号キー >
no tacacs-server key
```

### command_78
- mode: `config-if`
```config
tacacs-server source-interface < インタフェース名> < インタフェース番号 >
no tacacs-server source-interface
```

### tacacs-server timeout < タイムアウト時間>
- mode: `config`
```config
tacacs-server timeout < タイムアウト時間>
no tacacs-server timeout
```

### command_80
- mode: `config`
```config
aaa accounting commands < コマンドレベル > {< ユーザ名> | default} < アカウンティング方式>
no aaa accounting commands < コマンドレベル > {< ユーザ名 > | default}
```

