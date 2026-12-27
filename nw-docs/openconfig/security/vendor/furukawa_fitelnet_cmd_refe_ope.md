---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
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
- ope
- show
- vrf
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# Furukawa Fitelnet Security (IKE / IPsec) (cmd refe ope)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `exec`
```config
show crypto isakmp sa [{fvrf | vrf} <VRF 名 >] [{map <crypto-map 名 > | peer <VPN ピア > [port < ポート番号>] | client-
```

### command_2
- mode: `exec`
```config
show crypto ipsec sa [{fvrf | vrf} <VRF名>] [{map <crypto-map 名> | peer <VPN ピア> [port <ポート番号>] | client-
```

### VRF : vrf-A
- mode: `config-if`
```config
VRF : vrf-A
Interface : tunnel 59
```

### command_4
- mode: `exec`
```config
show crypto sa [{fvrf | vrf} <VRF 名>] [{map <crypto-map 名 > | peer <VPN ピア > [port< ポート番号>] | client-address
```

### command_5
- mode: `exec`
```config
show crypto session [{fvrf | vrf} <VRF 名 >] [map <crypto-map 名 > | peer <VPN ピア > [port < ポート番号 >] | client-
```

### DNS Address : xxx.xxx.xxx.xxx, xxx.xxx.xxx.xxx
- mode: `config`
```config
DNS Address : xxx.xxx.xxx.xxx, xxx.xxx.xxx.xxx
```

### command_7
- mode: `exec`
```config
show crypto map [tunnel < インタフェース番号 > | map <crypto-map名> | remote {< 電話番号> | sip-profile < プロファ
```

### IPsec tunnel 1 is up established
- mode: `config`
```config
IPsec tunnel 1 is up established
```

### IPsec tunnel 17000003 is up established
- mode: `config`
```config
IPsec tunnel 17000003 is up established
```

### IPsec tunnel 17000004 is up established
- mode: `config`
```config
IPsec tunnel 17000004 is up established
```

### IPsec tunnel 2 is down
- mode: `config`
```config
IPsec tunnel 2 is down
IPsec tunnel 3 is down
```

### show crypto isakmp status
- mode: `exec`
```config
show crypto isakmp status
```

### command_13
- mode: `config`
```config
crypto isakmp key-display has been enabled since 00:00:00 2013/ 1/ 1 by root
```

### crypto isakmp key-display has been enabled since
- mode: `config`
```config
crypto isakmp key-display has been enabled since
```

### command_15
- mode: `exec`
```config
show crypto statistics [global | policy-manager [ike-version 1 | ike-version 2]]
```

### command_16
- mode: `exec`
```config
show crypto isakmp statistics [{ikev1 | ikev2}] [detail]
```

### IPsec SA exist : 0
- mode: `config`
```config
IPsec SA exist : 0
```

### Tunnel interface is shutdown : 0
- mode: `config-if`
```config
Tunnel interface is shutdown : 0
Tunnel interface is not ready : 0
```

### Crypto operation failed : 0
- mode: `config`
```config
Crypto operation failed : 0
```

### No IPsec rules configured : 0
- mode: `config`
```config
No IPsec rules configured : 0
```

### Encapsulation mode mismatch : 0
- mode: `config`
```config
Encapsulation mode mismatch : 0
```

### tunnel if is inactive : 0
- mode: `config`
```config
tunnel if is inactive : 0
```

### tunnel if is shutdown : 0
- mode: `config`
```config
tunnel if is shutdown : 0
```

### IPsec rules deleted : 0
- mode: `config`
```config
IPsec rules deleted : 0
```

### Tunnel interface is not ready
- mode: `config-if`
```config
Tunnel interface is not ready
```

### Encapsulation mode mismatch
- mode: `config`
```config
Encapsulation mode mismatch
```

### show crypto radius [<認証グループ名 >]
- mode: `exec`
```config
show crypto radius [<認証グループ名 >]
```

### command_28
- mode: `config`
```config
crypto radius send accounting {on|off} {all | group <認証グループ名 >}
```

### command_29
- mode: `exec`
```config
show crypto isakmp negotiation-fail-buffer [fvrf <VRF名>] [peer <VPN ピア >] [hex]
```

### crypto isakmp discard [<crypto-map名>]
- mode: `config`
```config
crypto isakmp discard [<crypto-map名>]
no crypto isakmp discard [<crypto-map名 >]
```

### ipsec connect < インタフェース番号>
- mode: `config`
```config
ipsec connect < インタフェース番号>
```

### ipsec disconnect [< インタフェース番号>]
- mode: `config`
```config
ipsec disconnect [< インタフェース番号>]
```

### show crypto isakmp discard
- mode: `exec`
```config
show crypto isakmp discard
```

### crypto isakmp key-display
- mode: `config`
```config
crypto isakmp key-display
no crypto isakmp key-display
```

### command_35
- mode: `config`
```config
crypto pki key generate {rsa label <鍵ペア名> [modulus < 鍵長>] | ecdsa label < 鍵ペア名 > [<公開鍵パラメータ >}
```

### crypto pki key zeroize [< 署名アルゴリズム >] < 鍵ペア名 >
- mode: `config`
```config
crypto pki key zeroize [< 署名アルゴリズム >] < 鍵ペア名 >
```

### command_37
- mode: `exec`
```config
show crypto pki key mypubkey [< 署名アルゴリズム >] [label < 鍵ペア名 >]
```

### crypto pki enroll <鍵ペア名>
- mode: `config`
```config
crypto pki enroll <鍵ペア名>
```

### IPv6 address:
- mode: `config`
```config
IPv6 address:
```

### command_40
- mode: `config`
```config
crypto pki add certificate <本装置証明書名> < 鍵ペア名 > [pem file < ファイル名 >]
```

### crypto pki crl request <本装置証明書名 >
- mode: `config`
```config
crypto pki crl request <本装置証明書名 >
```

### command_42
- mode: `config`
```config
crypto pki delete certificate [<本装置証明書名 > | label [<鍵ペア名>]]
```

### crypto pki delete crl
- mode: `config`
```config
crypto pki delete crl
```

### command_44
- mode: `exec`
```config
show crypto pki certificates [<本装置証明書名> | ca [<CA証明書名>]]
```

### DNS = xxxxx.xxxxx.xxxxx
- mode: `config`
```config
DNS = xxxxx.xxxxx.xxxxx
```

### DNS = xxxxx.xxxxx.xxxxx.xxxxx
- mode: `config`
```config
DNS = xxxxx.xxxxx.xxxxx.xxxxx
```

### show crypto pki crls
- mode: `exec`
```config
show crypto pki crls
```

### command_48
- mode: `config`
```config
crypto pki add ca certificate <CA証明書名 > <Index値> [pem file < ファイル名>]
```

### command_49
- mode: `config`
```config
crypto pki delete ca certificate [<CA証明書名> [<Index値 >]]
```

### command_50
- mode: `config`
```config
crypto pki import {store file < ファイル名> [password <パスワード >] | pkcs12 < ファイル名 > < パスワード >[label <
```

### command_51
- mode: `config`
```config
crypto pki export {store file < ファイル名> [password <パスワード >] | pkcs12 < ファイル名> < パスワード > label <
```

### command_52
- mode: `config`
```config
crypto pki key import [< 署名アルゴリズム >] label < 鍵ペア名 > pem file < ファイル名 > [password < パスワード >]
```

### command_53
- mode: `config`
```config
crypto pki key export [< 署名アルゴリズム >] label < 鍵ペア名 > pem file < ファイル名 > [password < パスワード >]
```

### command_54
- mode: `exec`
```config
show crypto ip name-server [status | resolver-cache [<VPN ピアドメイン名>]]
```

### command_55
- mode: `config`
```config
crypto group-security server release-master [timeout <遷移タイムアウト時間>]
```

### crypto group-security server skip-init
- mode: `config`
```config
crypto group-security server skip-init
```

### command_57
- mode: `exec`
```config
show crypto group-security client sa [map <crypto-map名>|server < サーバアドレス >|interface tunnel < インタフェー
```

### Interface : Tunnel 1
- mode: `config-if`
```config
Interface : Tunnel 1
```

### command_59
- mode: `exec`
```config
show crypto group-security server sa [policy < マルチポイント SA ポリシー名 >] [summary [peer]]
```

### show crypto group-security server ha
- mode: `exec`
```config
show crypto group-security server ha
```

### show ip route [vrf <VRF名>] <Prefix> counter
- mode: `exec`
```config
show ip route [vrf <VRF名>] <Prefix> counter
```

### show crypto isakmp negotiation lockout
- mode: `exec`
```config
show crypto isakmp negotiation lockout
```

### show l2tpv2 l2tpv2-tunnel [detail]
- mode: `exec`
```config
show l2tpv2 l2tpv2-tunnel [detail]
```

### command_64
- mode: `config`
```config
Tunnel id 1 is up, remote id is 16493, 1 active sessions
```

### command_65
- mode: `config`
```config
Tunnel state is established, time since change 00:08:47
```

### show l2tpv2 session [detail]
- mode: `exec`
```config
show l2tpv2 session [detail]
```

### Interface is tunnel17000001
- mode: `config-if`
```config
Interface is tunnel17000001
```

### show l2tpv2 statistics global {all|l2tpv2|ppp}
- mode: `exec`
```config
show l2tpv2 statistics global {all|l2tpv2|ppp}
```

### command_69
- mode: `exec`
```config
show l2tpv2 statistics l2tpv2-tunnel {id < トンネル ID>|all}
```

### command_70
- mode: `exec`
```config
show l2tpv2 statistics session {tunnel < トンネルインタフェース番号>|username < ユーザ名>|all}
```

### Tunnel IF num : 17000001
- mode: `config`
```config
Tunnel IF num : 17000001
```

### command_72
- mode: `exec`
```config
show ppp [inner-inet [interface {tunnel < インタフェース番号>|ipsec <IPsec 番号>}| username < ユーザ名 >]] |[inner-vrf
```

### show ppp [inner-inet|inner-vrf <VRF名 >] detail
- mode: `exec`
```config
show ppp [inner-inet|inner-vrf <VRF名 >] detail
```

### command_74
- mode: `exec`
```config
show l2tpv3 l2tpv3-tunnel [{all | fvrf <VRF名> | tunnel-profile < プロファイル名 >}][summary]
show l2tpv3 control-connection [{all | fvrf <VRF名> | tunnel-profile < プロファイル名 >}] [summary]
show l2tpv3 session [{all | fvrf <VRF名 >}] [bridge-group < ブリッジグループ番号 >] [summary]
show l2tpv3 session pseudowire <Pseudowire名 > [summary]
show l2tpv3 session < インタフェース番号 > [summary]
```

### Hostname(local/remote): local_A/remote_A
- mode: `config`
```config
Hostname(local/remote): local_A/remote_A
```

### Hostname(local/remote): local_B/remote_B
- mode: `config`
```config
Hostname(local/remote): local_B/remote_B
```

### show l2tpv3 statistics global
- mode: `exec`
```config
show l2tpv3 statistics global
show l2tpv3 statistics l2tpv3-tunnel [{all | fvrf <VRF名> | tunnel-profile < プロファイル名>}]
```

### show l2tpv3 pseudowire [<PSEUDOWIRE名 >]
- mode: `exec`
```config
show l2tpv3 pseudowire [<PSEUDOWIRE名 >]
show l2tpv3 pseudowire [[fvrf <VRF名>] [bridge-group < ブリッジグループ番号>]]
```

### mtu : 1500
- mode: `config`
```config
mtu : 1500
```

### command_80
- mode: `config`
```config
crypto isakmp tasktrace filter permit {all | peer <VPN ピア > [port < ポート番号>] [fvrf <VRF 名>]} [disable {hit-count <
```

