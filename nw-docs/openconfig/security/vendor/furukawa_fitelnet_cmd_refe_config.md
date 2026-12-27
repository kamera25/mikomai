---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: security
category: configuration
command_type: configure
openconfig_paths:
- /security
yang_modules:
- security/openconfig-security-ike.yang
- security/openconfig-security-ipsec.yang
- security/openconfig-security-types.yang
- security/openconfig-security.yang
parent_index: openconfig/security/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- security
- furukawa_fitelnet
- ipsec
- ike
- ikev2
- vpn
- sa
- tunnel
- furukawa
- fitelnet
- cmd
- refe
- config
- crypto
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# Furukawa Fitelnet Security (IKE / IPsec) (cmd refe config)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### crypto isakmp policy <ISAKMP ポリシー名>
- mode: `config`
```config
crypto isakmp policy <ISAKMP ポリシー名>
no crypto isakmp policy <ISAKMP ポリシー名 >
```

### command_2
- mode: `config`
```config
crypto isakmp keepalive-params {[no-reconnect][max-initiate <最大DPD開始数 >]}
no crypto isakmp keepalive-params {[no-reconnect][max-initiate <最大 DPD開始数>]}
590
```

### crypto isakmp rekey continuous-channel
- mode: `config`
```config
crypto isakmp rekey continuous-channel
no crypto isakmp rekey continuous-channel
```

### command_4
- mode: `config`
```config
crypto isakmp security-association softlimit {initiate | respond} seconds <差動時間>
no crypto isakmp security-association softlimit {initiate | respond} seconds <差動時間>
```

### crypto isakmp tos <TOS フィールド値 >
- mode: `config`
```config
crypto isakmp tos <TOS フィールド値 >
no crypto isakmp tos [<TOS フィールド値>]
```

### crypto ipsec udp-encapsulation-force
- mode: `config`
```config
crypto ipsec udp-encapsulation-force
no crypto ipsec udp-encapsulation-force
```

### authentication <認証方式 >
- mode: `config`
```config
authentication <認証方式 >
no authentication
```

### dont-route
- mode: `config`
```config
dont-route
no dont-route
```

### encryption <暗号化アルゴリズム >
- mode: `config`
```config
encryption <暗号化アルゴリズム >
no encryption [<暗号化アルゴリズム >]
```

### command_10
- mode: `config`
```config
encryption-keysize aes <鍵長の下限値> < 鍵長の上限値 > <優先する鍵長>
no encryption-keysize[aes [<鍵長の下限値> < 鍵長の上限値 > <優先する鍵長>]]
```

### command_11
- mode: `config`
```config
encryption-keysize aes-gcm <鍵長の下限値 > <鍵長の上限値> < 優先する鍵長 >
no encryption-keysize [aes-gcm [<鍵長の下限値 > <鍵長の上限値> < 優先する鍵長 >]]
```

### group <DH グループ番号 >
- mode: `config`
```config
group <DH グループ番号 >
no group
```

### hash < ハッシュアルゴリズム >
- mode: `config`
```config
hash < ハッシュアルゴリズム >
no hash
```

### lifetime <生存時間 > [jitter < ジッタ時間>]
- mode: `config`
```config
lifetime <生存時間 > [jitter < ジッタ時間>]
no lifetime
599
```

### crypto keyring < キーリング名 >
- mode: `config`
```config
crypto keyring < キーリング名 >
no crypto keyring < キーリング名>
```

### command_16
- mode: `config`
```config
pre-shared-key {address <VPN ピア > | host < ホスト名 > | user < ユーザ名> | key-id {ascii | binary} < キーID 名> | tel-
key-id <TEL キーID名> sha-256} key {<Pre-shared Key> | {ascii | binary} <Pre-shared Key> [{secret | private} [encrypted]]}
no pre-shared-key {address <VPN ピア > | host < ホスト名> | user < ユーザ名> | key-id {ascii | binary} < キー ID名 > |
tel-key-id <TEL キーID 名 > sha-256} [key {<Pre-shared Key> | {ascii | binary} <Pre-shared Key> [{secret | private}
encrypted]}]
```

### initiate-mode < ネゴシエーションモード >
- mode: `config`
```config
initiate-mode < ネゴシエーションモード >
no initiate-mode
```

### set negotiation expire-time < エクスパイア時間>
- mode: `config`
```config
set negotiation expire-time < エクスパイア時間>
no set negotiation expire-time
```

### set negotiation mode responder-only
- mode: `config`
```config
set negotiation mode responder-only
no set negotiation mode responder-only
```

### command_20
- mode: `config`
```config
set negotiation retry timer <再送間隔 > limit <再送回数> timer-max < 最大再送間隔> guard-time < 再送ガード時間>
no set negotiation retry
604
```

### set rekey continuous-channel
- mode: `config`
```config
set rekey continuous-channel
no set rekey continuous-channel
```

### set rekey dont-initiate
- mode: `config`
```config
set rekey dont-initiate
no set rekey dont-initiate
```

### set rekey dont-send-delete
- mode: `config`
```config
set rekey dont-send-delete
no set rekey dont-send-delete
```

### command_24
- mode: `config`
```config
set security-association softlimit {initiate | respond} seconds <差動時間>
no set security-association softlimit {initiate | respond} seconds <差動時間 >
```

### set udp-encapsulation-force
- mode: `config`
```config
set udp-encapsulation-force
no set udp-encapsulation-force
```

### crypto ipsec policy <IPSEC ポリシー名 >
- mode: `config`
```config
crypto ipsec policy <IPSEC ポリシー名 >
no crypto ipsec policy <IPSEC ポリシー名>
```

### mode < 通信モード >
- mode: `config`
```config
mode < 通信モード >
no mode [< 通信モード >]
610
```

### set pfs {< グループ番号 >}
- mode: `config`
```config
set pfs {< グループ番号 >}
no set pfs
```

### set security-association always-up
- mode: `config`
```config
set security-association always-up
no set security-association always-up
```

### command_30
- mode: `config`
```config
crypto ipsec security-association lifetime seconds <生存時間>
no crypto ipsec security-association lifetime seconds
```

### command_31
- mode: `config`
```config
set security-association lifetime seconds <生存時間 >
no set security-association lifetime seconds
```

### command_32
- mode: `config`
```config
crypto ipsec security-association softlimit {seqnum <差動値 > | {initiate | respond} seconds <差動時間> [jitter < ジッタ
```

### command_33
- mode: `config`
```config
set security-association softlimit {seqnum <差動値 > | {initiate | respond} seconds <差動時間> [jitter < ジッタ時間 >]}
no set security-association softlimit {seqnum | {initiate | respond} seconds}
```

### command_34
- mode: `config`
```config
set security-association transform-keysize aes <鍵長の下限値> < 鍵長の上限値> <優先する鍵長>
no set security-association transform-keysize aes
```

### command_35
- mode: `config`
```config
set security-association transform-keysize aes-gcm < 鍵長の下限値 > < 鍵長の上限値 > < 優先する鍵長 >
no set security-association transform-keysize aes-gcm
```

### command_36
- mode: `config`
```config
set security-association transform [<暗号化アルゴリズム > | <認証アルゴリズム >]
no set security-association transform
```

### set esn {enable | disable}
- mode: `config`
```config
set esn {enable | disable}
no set esn
```

### command_38
- mode: `config`
```config
set udp-encapsulation <UDP カプセル化方式> [keepalive interval < 送信間隔> [always-send]]
no set udp-encapsulation [<UDP カプセル化方式 > [keepalive interval <送信間隔 > [always-send]]]
```

### crypto ipsec selector <IPSEC セレクタ名 >
- mode: `config`
```config
crypto ipsec selector <IPSEC セレクタ名 >
no crypto ipsec selector <IPSEC セレクタ名>
```

### command_40
- mode: `config`
```config
src < セレクタ番号 > {ipv4 | ipv6} {any | <src-address> <src-netmask> | <src-prefix>} [protocol{any|< プロトコル番号 >}]
no src <セレクタ番号> [{ipv4 | ipv6} {any | <src-address> <src-netmask> | <src-prefix>}] [protocol{any|<プロトコル番号>}]
622
```

### command_41
- mode: `config`
```config
dst < セレクタ番号 > {ipv4 | ipv6} {any | <dst-address> <dst-netmask> | <dst-prefix>} [protocol{any|<< プロトコル番号>}]
no dst < セレクタ番号 > [{ipv4 | ipv6} {any | <dst-address> <dst-netmask> | <dst-prefix>}] [protocol{any|<< プロトコル番
```

### crypto isakmp profile <ISAKMP プロファイル名>
- mode: `config`
```config
crypto isakmp profile <ISAKMP プロファイル名>
no crypto isakmp profile <ISAKMP プロファイル名 >
```

### fvrf <VRF名>
- mode: `config`
```config
fvrf <VRF名>
no fvrf
```

### ike-version {1 | 2}
- mode: `config`
```config
ike-version {1 | 2}
no ike-version
```

### isakmp authorization fixed-tunnel-check
- mode: `config`
```config
isakmp authorization fixed-tunnel-check
no isakmp authorization fixed-tunnel-check
```

### isakmp authorization list <許可方式名 >
- mode: `config`
```config
isakmp authorization list <許可方式名 >
no isakmp authorization list
```

### keyring < キーリング名>
- mode: `config`
```config
keyring < キーリング名>
no keyring
```

### command_48
- mode: `config-if`
```config
local-address {<送信元 IP アドレス > | source-interface < インタフェース名> < インタフェース番号>}
no local-address [{<送信元IP アドレス > | source-interface < インタフェース名 > < インタフェース番号>}]
628
```

### command_49
- mode: `config`
```config
local-key {<Pre-shared Key> | {ascii | binary} <Pre-shared Key> [{secret | private} [encrypted]] | ngn-sip tunnel-password}
no local-key [{<Pre-shared Key> | {ascii | binary} <Pre-shared Key> [{secret | private}] [encrypted] | ngn-sip tunnel-
password}]
629
```

### command_50
- mode: `config`
```config
match identity {address <VPN ピア > | host < ホスト名 > | user < ユーザ名 > | dn < 識別名 > | key-id {ascii | binary} < キー
```

### command_51
- mode: `config`
```config
self-identity {address <本装置のアドレス > | fqdn < ホスト名> | user-fqdn < ユーザ名> | dn < 識別名> | key-id {ascii |
binary} < キー ID名 > | tel-key-id <TEL キーID 名> sha256}
no self-identity
632
```

### set ipsec-policy <IPSEC ポリシー名 >
- mode: `config`
```config
set ipsec-policy <IPSEC ポリシー名 >
no set ipsec-policy
```

### set isakmp-policy <ISAKMP ポリシー名>
- mode: `config`
```config
set isakmp-policy <ISAKMP ポリシー名>
no set isakmp-policy
634
```

### command_54
- mode: `config`
```config
set peer {<VPNピアアドレス> | domain <VPNピアドメイン名> [{v4 | v6}]|sip-profile <SIPプロファイル名> | sip-radius }
no set peer [{<VPN ピアアドレス > | domain <VPN ピアドメイン名> [{v4 | v6}]|sip-profile <SIP プロファイル名> | sip-
radius}]
635
```

### crypto map < セレクタ名 > ipsec-isakmp [dynamic]
- mode: `config`
```config
crypto map < セレクタ名 > ipsec-isakmp [dynamic]
no crypto map < セレクタ名> ipsec-isakmp [dynamic]
```

### link-state sync-sa
- mode: `config`
```config
link-state sync-sa
no link-state sync-sa
637
```

### match address <IPSEC セレクタ名>
- mode: `config`
```config
match address <IPSEC セレクタ名>
no match address
```

### set isakmp-profile <ISAKMP プロファイル名>
- mode: `config`
```config
set isakmp-profile <ISAKMP プロファイル名>
no set isakmp-profile
```

### vrf <VRF名 >
- mode: `config`
```config
vrf <VRF名 >
no vrf
```

### aaa local group <認証グループ名 >
- mode: `config`
```config
aaa local group <認証グループ名 >
no aaa local group <認証グループ名>
```

### command_61
- mode: `config`
```config
username < ユーザ名 > password < パスワード > [{secret | private} [encrypted]]
no username < ユーザ名> [password < パスワード > [{secret | private} encrypted]]
641
```

### username < ユーザ名 > interface tunnel < インタフェース番号>
- mode: `config-if`
```config
username < ユーザ名 > interface tunnel < インタフェース番号>
no username < ユーザ名> [interface tunnel < インタフェース番号 >]
```

### command_63
- mode: `config`
```config
username < ユーザ名 > isakmp keepalive [interval <送信間隔>] [always-send | no-send]
no username < ユーザ名> [isakmp keepalive [interval < 送信間隔 >] [always-send | no-send]]
643
```

### command_64
- mode: `config`
```config
username <ユーザ名> isakmp negotiation retry timer <再送間隔> limit <再送回数> timer-max <最大再送間隔> guard-
time <再送ガード時間>
no username < ユーザ名> [isakmp negotiation retry timer < 再送間隔> limit < 再送回数> timer-max < 最大再送間隔>
guard-time <再送ガード時間 >]
644
```

### command_65
- mode: `config`
```config
username < ユーザ名 > isakmp negotiation expire-time < エクスパイア時間 >
no username < ユーザ名> [isakmp negotiation expire-time < エクスパイア時間>]
```

### command_66
- mode: `config`
```config
aaa authentication ike-client <拡張認証方式名 > <認証方式> < 認証グループ名>
no aaa authentication ike-client <拡張認証方式名>
```

### client authentication list <拡張認証方式名 > [skip]
- mode: `config`
```config
client authentication list <拡張認証方式名 > [skip]
no client authentication list
647
```

### command_68
- mode: `config`
```config
client authentication type {chap | eap-md5-to-chap | eap-md5 | eap-tls | eap-mschapv2 | peap-mschapv2}
no client authentication type {chap | eap-md5-to-chap | eap-md5 | eap-tls | eap-mschapv2| peap-mschapv2}
648
```

### client authentication eap-only
- mode: `config`
```config
client authentication eap-only
no client authentication eap-only
649
```

### client authentication eap-identity request
- mode: `config`
```config
client authentication eap-identity request
no client authentication eap-identity request
```

### command_71
- mode: `config`
```config
client authentication my-name < ユーザ ID> password < パスワード > [{secret | private} [encrypted]]
no client authentication my-name [< ユーザ ID> password < パスワード > [{secret | private} encrypted]]
```

### attribute ignore <attribute番号>
- mode: `config`
```config
attribute ignore <attribute番号>
no attribute [ignore]
651
```

### attribute <attribute 番号> disable
- mode: `config`
```config
attribute <attribute 番号> disable
no attribute [<attribute 番号> disable]
```

### attribute 31 include-in-access-req
- mode: `config`
```config
attribute 31 include-in-access-req
no attribute [31 include-in-access-req]
```

### attribute 31 include-in-acct-req
- mode: `config`
```config
attribute 31 include-in-acct-req
no attribute [31 include-in-acct-req]
```

### attribute 31 extend-with-prefixlen <有効プレフィックス長>
- mode: `config`
```config
attribute 31 extend-with-prefixlen <有効プレフィックス長>
no attribute [31 extend-with-prefixlen [<有効プレフィックス長>]]
```

### attribute 81 include-in-access-req
- mode: `config`
```config
attribute 81 include-in-access-req
no attribute [81 include-in-access-req]
```

### attribute 81 include-in-acct-req
- mode: `config`
```config
attribute 81 include-in-acct-req
no attribute [81 include-in-acct-req]
```

### nas-identifier <NAS-Identifier>
- mode: `config`
```config
nas-identifier <NAS-Identifier>
no nas-identifier [<NAS-Identifier>]
```

### nas-port-type <NAS-Port-Type値>
- mode: `config`
```config
nas-port-type <NAS-Port-Type値>
no nas-port-type <NAS-Port-Type値 >
```

