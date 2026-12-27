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
- clear
- show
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
- mode: `config`
```config
clear crypto isakmp sa [{fvrf | vrf} <VRF名>] [map <crypto-map 名> | peer <VPN ピア > [port < ポート番号>] | client-
address <通知アドレス > | client-identity < ユーザ名>]
```

### command_2
- mode: `config`
```config
clear crypto ipsec sa [{fvrf | vrf} <VRF名>] [map <crypto-map 名> | peer <VPN ピア > [port < ポート番号 >] | client-
address <通知アドレス > | client-identity < ユーザ名>]
```

### command_3
- mode: `config`
```config
clear crypto sa [{fvrf | vrf} <VRF名>] [map <crypto-map名 > | peer <VPN ピア > [port < ポート番号 >] | client-address <
```

### command_4
- mode: `exec`
```config
show crypto isakmp sa [{fvrf | vrf} <VRF 名 >] [{map <crypto-map 名 > | peer <VPN ピア > [port < ポート番号>] | client-
address <通知アドレス > | client-identity < ユーザ名> | sip-profile [< プロファイル名>]}]
457
```

### command_5
- mode: `exec`
```config
show crypto ipsec sa [{fvrf | vrf} <VRF名>] [{map <crypto-map 名> | peer <VPN ピア> [port <ポート番号>] | client-
address <通知アドレス > | client-identity < ユーザ名> | sip-profile [< プロファイル名>]}]
459
```

### command_6
- mode: `exec`
```config
show crypto sa [{fvrf | vrf} <VRF 名>] [{map <crypto-map 名 > | peer <VPN ピア > [port< ポート番号>] | client-address
<通知アドレス > | client-identity < ユーザ名 > | sip-profile [< プロファイル名 >]}]
```

### command_7
- mode: `exec`
```config
show crypto session [{fvrf | vrf} <VRF 名 >] [map <crypto-map 名 > | peer <VPN ピア > [port < ポート番号 >] | client-
address <通知アドレス > | client-identity < ユーザ名>]
```

### command_8
- mode: `exec`
```config
show crypto map [tunnel < インタフェース番号 > | map <crypto-map名> | remote {< 電話番号> | sip-profile < プロファ
```

### show crypto isakmp status
- mode: `exec`
```config
show crypto isakmp status
```

### command_10
- mode: `config`
```config
clear crypto statistics [global | policy-manager]
```

### clear crypto isakmp statistics
- mode: `config`
```config
clear crypto isakmp statistics
```

### command_12
- mode: `exec`
```config
show crypto statistics [global | policy-manager [ike-version 1 | ike-version 2]]
```

### command_13
- mode: `exec`
```config
show crypto isakmp statistics [{ikev1 | ikev2}] [detail]
```

### command_14
- mode: `config`
```config
clear crypto radius [statistics | changeback-time | deadtime] [<認証グループ名>]
```

### show crypto radius [<認証グループ名 >]
- mode: `exec`
```config
show crypto radius [<認証グループ名 >]
492
```

### command_16
- mode: `config`
```config
crypto radius send accounting {on|off} {all | group <認証グループ名 >}
494
```

### clear crypto isakmp negotiation-fail-buffer
- mode: `config`
```config
clear crypto isakmp negotiation-fail-buffer
```

### command_18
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
499
```

### crypto isakmp key-display
- mode: `config`
```config
crypto isakmp key-display
no crypto isakmp key-display
```

### command_24
- mode: `config`
```config
crypto pki key generate {rsa label <鍵ペア名> [modulus < 鍵長>] | ecdsa label < 鍵ペア名 > [<公開鍵パラメータ >}
```

### crypto pki key zeroize [< 署名アルゴリズム >] < 鍵ペア名 >
- mode: `config`
```config
crypto pki key zeroize [< 署名アルゴリズム >] < 鍵ペア名 >
502
```

### command_26
- mode: `exec`
```config
show crypto pki key mypubkey [< 署名アルゴリズム >] [label < 鍵ペア名 >]
```

### crypto pki enroll <鍵ペア名>
- mode: `config`
```config
crypto pki enroll <鍵ペア名>
```

### command_28
- mode: `config`
```config
crypto pki add certificate <本装置証明書名> < 鍵ペア名 > [pem file < ファイル名 >]
```

### crypto pki crl request <本装置証明書名 >
- mode: `config`
```config
crypto pki crl request <本装置証明書名 >
```

### command_30
- mode: `config`
```config
crypto pki delete certificate [<本装置証明書名 > | label [<鍵ペア名>]]
```

### crypto pki delete crl
- mode: `config`
```config
crypto pki delete crl
```

### command_32
- mode: `exec`
```config
show crypto pki certificates [<本装置証明書名> | ca [<CA証明書名>]]
```

### show crypto pki crls
- mode: `exec`
```config
show crypto pki crls
```

### command_34
- mode: `config`
```config
crypto pki add ca certificate <CA証明書名 > <Index値> [pem file < ファイル名>]
510
```

### command_35
- mode: `config`
```config
crypto pki delete ca certificate [<CA証明書名> [<Index値 >]]
```

### command_36
- mode: `config`
```config
crypto pki import {store file < ファイル名> [password <パスワード >] | pkcs12 < ファイル名 > < パスワード >[label <
```

### command_37
- mode: `config`
```config
crypto pki export {store file < ファイル名> [password <パスワード >] | pkcs12 < ファイル名> < パスワード > label <
```

### command_38
- mode: `config`
```config
crypto pki key import [< 署名アルゴリズム >] label < 鍵ペア名 > pem file < ファイル名 > [password < パスワード >]
```

### command_39
- mode: `config`
```config
crypto pki key export [< 署名アルゴリズム >] label < 鍵ペア名 > pem file < ファイル名 > [password < パスワード >]
514
```

### command_40
- mode: `config`
```config
clear crypto ip name-server [status | resolver-cache [<VPN ピアドメイン名 >]]
```

### command_41
- mode: `exec`
```config
show crypto ip name-server [status | resolver-cache [<VPN ピアドメイン名>]]
516
```

### command_42
- mode: `config`
```config
clear crypto group-security server sa [policy < マルチポイント SA ポリシー名>]
```

### command_43
- mode: `config`
```config
clear crypto group-security server ha connection [< リモートアドレス >]
```

### clear crypto group-security server ha statistics
- mode: `config`
```config
clear crypto group-security server ha statistics
```

### clear ip route [vrf <VRF名 >] <Prefix> counter
- mode: `config`
```config
clear ip route [vrf <VRF名 >] <Prefix> counter
```

### command_46
- mode: `config`
```config
crypto group-security server release-master [timeout <遷移タイムアウト時間>]
```

### crypto group-security server skip-init
- mode: `config`
```config
crypto group-security server skip-init
```

### command_48
- mode: `exec`
```config
show crypto group-security client sa [map <crypto-map名>|server < サーバアドレス >|interface tunnel < インタフェー
```

### command_49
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

### clear crypto isakmp negotiation lockout
- mode: `config`
```config
clear crypto isakmp negotiation lockout
```

### show crypto isakmp negotiation lockout
- mode: `exec`
```config
show crypto isakmp negotiation lockout
```

### command_54
- mode: `config`
```config
clear l2tpv2 {all|local-name < ホスト名1>|remote-name < ホスト名2>|local-tunnel-id <ID 値 >|tunnel-profile <L2TPv2 プ
```

### clear l2tpv2 statistics global {all|l2tpv2|ppp}
- mode: `config`
```config
clear l2tpv2 statistics global {all|l2tpv2|ppp}
```

### command_56
- mode: `config`
```config
clear l2tpv2 statistics l2tpv2-tunnel {id < トンネル ID>|all}
```

### command_57
- mode: `config`
```config
clear l2tpv2 statistics session {tunnel < トンネルインタフェース番号 >|username < ユーザ名 >|all}
```

### command_58
- mode: `config-if`
```config
clear ppp {all|interface tunnel < インタフェース番号 >|username < ユーザ名 >} [moff]
536
```

### show l2tpv2 l2tpv2-tunnel [detail]
- mode: `exec`
```config
show l2tpv2 l2tpv2-tunnel [detail]
```

### show l2tpv2 session [detail]
- mode: `exec`
```config
show l2tpv2 session [detail]
```

### show l2tpv2 statistics global {all|l2tpv2|ppp}
- mode: `exec`
```config
show l2tpv2 statistics global {all|l2tpv2|ppp}
541
```

### command_62
- mode: `exec`
```config
show l2tpv2 statistics l2tpv2-tunnel {id < トンネル ID>|all}
```

### command_63
- mode: `exec`
```config
show l2tpv2 statistics session {tunnel < トンネルインタフェース番号>|username < ユーザ名>|all}
```

### command_64
- mode: `exec`
```config
show ppp [inner-inet [interface {tunnel < インタフェース番号>|ipsec <IPsec 番号>}| username < ユーザ名 >]] |[inner-vrf
```

### show ppp [inner-inet|inner-vrf <VRF名 >] detail
- mode: `exec`
```config
show ppp [inner-inet|inner-vrf <VRF名 >] detail
```

### command_66
- mode: `config`
```config
clear l2tpv3 control-connection [{all | fvrf <VRF名> | tunnel-profile < プロファイル名>}]
clear l2tpv3 session [{all | fvrf <VRF名>}] [bridge-group < ブリッジグループ番号>]
clear l2tpv3 session pseudowire <pseudowire名>
clear l2tpv3 session < インタフェース番号>
```

### command_67
- mode: `config`
```config
l2tpv3 connect {< インタフェース番号 >| pseudowire <pseudowire名>}
```

### clear l2tpv3 statistics global
- mode: `config`
```config
clear l2tpv3 statistics global
clear l2tpv3 statistics l2tpv3-tunnel [{all | fvrf <VRF名 > | tunnel-profile < プロファイル名>}]
```

### command_69
- mode: `exec`
```config
show l2tpv3 l2tpv3-tunnel [{all | fvrf <VRF名> | tunnel-profile < プロファイル名 >}][summary]
show l2tpv3 control-connection [{all | fvrf <VRF名> | tunnel-profile < プロファイル名 >}] [summary]
show l2tpv3 session [{all | fvrf <VRF名 >}] [bridge-group < ブリッジグループ番号 >] [summary]
show l2tpv3 session pseudowire <Pseudowire名 > [summary]
show l2tpv3 session < インタフェース番号 > [summary]
```

### show l2tpv3 statistics global
- mode: `exec`
```config
show l2tpv3 statistics global
show l2tpv3 statistics l2tpv3-tunnel [{all | fvrf <VRF名> | tunnel-profile < プロファイル名>}]
590
```

### show l2tpv3 pseudowire [<PSEUDOWIRE名 >]
- mode: `exec`
```config
show l2tpv3 pseudowire [<PSEUDOWIRE名 >]
show l2tpv3 pseudowire [[fvrf <VRF名>] [bridge-group < ブリッジグループ番号>]]
```

### clear tasktrace buffer
- mode: `config`
```config
clear tasktrace buffer
```

### clear tasktrace statistics
- mode: `config`
```config
clear tasktrace statistics
```

### command_74
- mode: `config`
```config
crypto isakmp tasktrace filter permit {all | peer <VPN ピア > [port < ポート番号>] [fvrf <VRF 名>]} [disable {hit-count <
```

### show crypto isakmp tasktrace [detail]
- mode: `exec`
```config
show crypto isakmp tasktrace [detail]
763
```

### show tasktrace actives
- mode: `exec`
```config
show tasktrace actives
```

### show tasktrace buffer
- mode: `exec`
```config
show tasktrace buffer
```

### show tasktrace statistics
- mode: `exec`
```config
show tasktrace statistics
765
```

### tasktrace < タスクトレース機能グループ >
- mode: `config`
```config
tasktrace < タスクトレース機能グループ >
no tasktrace {all | < タスクトレース機能グループ >}
```

### tasktrace ipsec packet [<有効範囲>]
- mode: `config`
```config
tasktrace ipsec packet [<有効範囲>]
no tasktrace ipsec packet [<有効範囲 >]
```

