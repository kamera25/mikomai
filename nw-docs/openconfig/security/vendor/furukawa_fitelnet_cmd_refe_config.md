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

### crypto keyring < キーリング名 >
- mode: `config`
```config
crypto keyring < キーリング名 >
no crypto keyring < キーリング名>
```

### crypto ipsec policy <IPSEC ポリシー名 >
- mode: `config`
```config
crypto ipsec policy <IPSEC ポリシー名 >
no crypto ipsec policy <IPSEC ポリシー名>
```

### command_9
- mode: `config`
```config
crypto ipsec security-association lifetime seconds <生存時間>
no crypto ipsec security-association lifetime seconds
```

### command_10
- mode: `config`
```config
crypto ipsec security-association softlimit {seqnum <差動値 > | {initiate | respond} seconds <差動時間> [jitter < ジッタ
```

### command_11
- mode: `config`
```config
no crypto ipsec security-association softlimit {seqnum | {initiate | respond} seconds}
```

### crypto ipsec selector <IPSEC セレクタ名 >
- mode: `config`
```config
crypto ipsec selector <IPSEC セレクタ名 >
no crypto ipsec selector <IPSEC セレクタ名>
```

### crypto isakmp profile <ISAKMP プロファイル名>
- mode: `config`
```config
crypto isakmp profile <ISAKMP プロファイル名>
no crypto isakmp profile <ISAKMP プロファイル名 >
```

### crypto map < セレクタ名 > ipsec-isakmp [dynamic]
- mode: `config`
```config
crypto map < セレクタ名 > ipsec-isakmp [dynamic]
no crypto map < セレクタ名> ipsec-isakmp [dynamic]
```

### vrf <VRF名 >
- mode: `config`
```config
vrf <VRF名 >
```

### command_16
- mode: `config`
```config
crypto isakmp client configuration group <ISAKMP グループポリシー名 >
no crypto isakmp client configuration group <ISAKMP グループポリシー名>
```

### command_17
- mode: `config`
```config
dns < プライマリ DNS サーバアドレス > [< セカンダリ DNS サーバアドレス >]
```

### command_18
- mode: `config`
```config
crypto pki startup-import store file < ファイル名> [force] [password < パスワード > [<private | secret> [encrypted]]]
no crypto pki startup-import store file [< ファイル名 > [force] [password < パスワード > [<private | secret> [encrypted]]]]
```

### command_19
- mode: `config`
```config
crypto pki startup-import pkcs12 < ファイル名> [force] label < 鍵ペア名> cert-name <自装置証明書名 > ca-name <CA
```

### command_20
- mode: `config`
```config
no crypto pki startup-import pkcs12 [< ファイル名> [[force] label <鍵ペア名 > cert-name <自装置証明書名 > ca-name
```

### command_21
- mode: `config`
```config
crypto pki startup-import delete other-certificate
no crypto pki startup-import delete other-certificate
```

### command_22
- mode: `config`
```config
crypto isakmp keepalive [interval <送信間隔 >] [always-send | no-send]
no crypto isakmp keepalive
```

### command_23
- mode: `config`
```config
crypto isakmp keepalive-icmp [interval <送信間隔 >] [retry <再送間隔 >] [retransmit <再送回数 >] [always-send]
no crypto isakmp keepalive-icmp
```

### command_24
- mode: `config`
```config
crypto isakmp keepalive-icmp-params max-initiate <最大 ICMP Echo パケット送信開始数 >
no crypto isakmp keepalive-icmp-params [max-initiate <最大ICMP Echo パケット送信開始数>]
```

### crypto ipsec selector-check
- mode: `config`
```config
crypto ipsec selector-check
no crypto ipsec selector-check
```

### crypto ipsec replay-check disable
- mode: `config`
```config
crypto ipsec replay-check disable
no crypto ipsec replay-check
```

### crypto ipsec sequence-overflow disable
- mode: `config`
```config
crypto ipsec sequence-overflow disable
no crypto ipsec sequence-overflow
```

### crypto ipsec esn enable
- mode: `config`
```config
crypto ipsec esn enable
no crypto ipsec esn
```

### command_29
- mode: `config`
```config
crypto ipsec udp-encapsulation <UDP カプセル化方式 > [keepalive interval <送信間隔 > [always-send]]
no crypto ipsec udp-encapsulation [<UDP カプセル化方式> [keepalive interval < 送信間隔> [always-send]]]
```

### crypto ipsec responder udp-encapsulation spoofed
- mode: `config`
```config
crypto ipsec responder udp-encapsulation spoofed
no crypto ipsec responder udp-encapsulation spoofed
```

### command_31
- mode: `config-if`
```config
crypto isakmp tunnel-route {[vrf<VRF名 >] ip address <Nexthop アドレス > | ip interface {dhcp <DHCP クライアントイ
```

### command_32
- mode: `config-if`
```config
no crypto isakmp tunnel-route [{[vrf<VRF名 >] ip [address <Nexthop アドレス >] | ip [interface {dhcp <DHCP クライア
```

### command_33
- mode: `config`
```config
crypto ipsec-tunnel ike limit <最大 ISAKMP-SA/IKE SA数 >
no crypto ipsec-tunnel ike limit
```

### command_34
- mode: `config`
```config
crypto ipsec-tunnel ike threshold <許容ISAKMP-SA/IKE SA 数> offset < 復旧ISAKMP-SA/IKE SA 数>
no crypto ipsec-tunnel ike threshold
```

### command_35
- mode: `config`
```config
crypto ipsec-tunnel ipsec-in limit <最大IPSEC-SA/CHILE SA 数>
no crypto ipsec-tunnel ipsec-in limit
```

### command_36
- mode: `config`
```config
crypto ipsec-tunnel ipsec-in threshold <許容IPSEC-SA/CHILD SA数 > offset <復旧IPSEC-SA/CHILD SA数 >
no crypto ipsec-tunnel ipsec-in threshold
```

### crypto ipsec-tunnel session limit <最大 VPN ピア数>
- mode: `config`
```config
crypto ipsec-tunnel session limit <最大 VPN ピア数>
no crypto ipsec-tunnel session limit
```

### command_38
- mode: `config`
```config
crypto ipsec-tunnel session threshold <許容VPN ピア数 > offset <復旧VPN ピア数>
no crypto ipsec-tunnel session threshold
```

### description <説明 >
- mode: `config`
```config
description <説明 >
```

### crypto isakmp negotiation limit <最大値 >
- mode: `config`
```config
crypto isakmp negotiation limit <最大値 >
no crypto isakmp negotiation limit
```

### command_41
- mode: `config`
```config
crypto isakmp negotiation cookie-req < ネゴシエーション数>
no crypto isakmp negotiation cookie-req
```

### command_42
- mode: `config`
```config
crypto isakmp negotiation lockout failed <認証失敗回数 > duaration <認証監視期間> block < ロックアウト期間>
no crypto isakmp negotiation lockout failed <認証失敗回数> duaration <認証監視期間 > block < ロックアウト期間 >
```

### command_43
- mode: `config`
```config
crypto isakmp negotiation delete half-sa [cookie-req [<COOKIE送信期間>]]
no crypto isakmp negotiation delete half-sa [cookie-req [<COOKIE送信期間 >]]
```

### command_44
- mode: `config`
```config
crypto ip dns-params {[cache-ttl <生存時間>] [no-auto-refresh]}
no crypto ip dns-params [[cache-ttl <生存時間>] [no-auto-refresh]]
```

### command_45
- mode: `config`
```config
crypto ip dns-query auto-refresh max-initiate <最大クエリ開始数 > max-pending <最大同時クエリ数 >
no crypto ip dns-query auto-refresh [max-initiate <最大クエリ開始数 > max-pending <最大同時クエリ数 >]
```

### command_46
- mode: `config`
```config
crypto ip dns-query negotiation max-initiate <最大クエリ開始数 > max-pending <最大同時クエリ数 >
no crypto ip dns-query negotiation [max-initiate <最大クエリ開始数> max-pending < 最大同時クエリ数>]
```

### crypto ip dns-query timeout < タイムアウト時間 >
- mode: `config`
```config
crypto ip dns-query timeout < タイムアウト時間 >
no crypto ip dns-query timeout < タイムアウト時間>
```

### crypto ip domain-name < ドメイン名>
- mode: `config`
```config
crypto ip domain-name < ドメイン名>
no crypto ip domain-name [< ドメイン名>]
```

### command_49
- mode: `config-if`
```config
crypto ip name-server <DNS サーバ > [source-interface < インタフェース名> < インタフェース番号>]
no crypto ip name-server <DNS サーバ > [source-interface < インタフェース名 > < インタフェース番号>]
```

### crypto ipsec ikev2 delay old-sa-delete <遅延時間 >
- mode: `config`
```config
crypto ipsec ikev2 delay old-sa-delete <遅延時間 >
no crypto ipsec ikev2 delay old-sa-delete [<遅延時間>]
```

### command_51
- mode: `config`
```config
crypto ipsec ikev2 delay old-sa-delete-ack <遅延時間>
no crypto ipsec ikev2 delay old-sa-delete-ack [<遅延時間>]
```

### command_52
- mode: `config`
```config
crypto ipsec ikev1 delay received-sa-delete <遅延時間 >
no crypto ipsec ikev1 delay received-sa-delete [<遅延時間 >]
```

### command_53
- mode: `config`
```config
crypto isakmp negotiation always-up-params interval <監視間隔> max-initiate < 最大ネゴシエーション開始数> max-
```

### no crypto isakmp negotiation always-up-params
- mode: `config`
```config
no crypto isakmp negotiation always-up-params
```

### command_55
- mode: `config`
```config
crypto isakmp negotiation expire-time < エクスパイア時間>
no crypto isakmp negotiation expire-time
```

### command_56
- mode: `config`
```config
crypto isakmp negotiation first-expire-time < エクスパイア時間>
no crypto isakmp negotiation first-expire-time < エクスパイア時間 >
```

### command_57
- mode: `config`
```config
crypto isakmp negotiation error-notify {timer < エクスパイア時間>| no-send}
no crypto isakmp negotiation error-notify {timer < エクスパイア時間>| no-send}
```

### command_58
- mode: `config`
```config
crypto isakmp negotiation protected-rekey-interval < リキー間隔>
no crypto isakmp negotiation protected-rekey-interval
```

### command_59
- mode: `config`
```config
crypto isakmp negotiation retry timer <再送間隔> limit <再送回数> timer-max <最大再送間隔> guard-time <再送ガー
```

### no crypto isakmp negotiation retry
- mode: `config`
```config
no crypto isakmp negotiation retry
```

### command_61
- mode: `config`
```config
crypto isakmp negotiation-fail-buffer < ログ収集数> [size < ログサイズ >]
no crypto isakmp negotiation-fail-buffer
```

### crypto isakmp no-invalid-spi
- mode: `config`
```config
crypto isakmp no-invalid-spi
no crypto isakmp no-invalid-spi
```

### crypto isakmp ikev2-mtu { <mtu長> | respond ｝
- mode: `config`
```config
crypto isakmp ikev2-mtu { <mtu長> | respond ｝
no crypto isakmp ikev2-mtu [ <mtu長> | respond ]
```

### crypto ipsec qm-addr-zero-any
- mode: `config`
```config
crypto ipsec qm-addr-zero-any
no crypto ipsec qm-addr-zero-any
```

### crypto session identification address
- mode: `config`
```config
crypto session identification address
no crypto session identification address
```

### command_66
- mode: `config`
```config
crypto isakmp negotiation protected-rekey-interval
```

### crypto session reject-duplicated-request
- mode: `config`
```config
crypto session reject-duplicated-request
no crypto session reject-duplicated-request
```

### crypto session release idle-time < セッションアイドル時間 >
- mode: `config`
```config
crypto session release idle-time < セッションアイドル時間 >
no crypto session release idle-time [< セッションアイドル時間>]
```

### command_69
- mode: `config`
```config
crypto session release ipsec-lost-time {<継続時間1> [first < 継続時間2>] | first < 継続時間2>}
no crypto session release ipsec-lost-time [<継続時間1> [first < 継続時間2>] | first < 継続時間2>]
```

### crypto session release isakmp-lost-time <継続時間>
- mode: `config`
```config
crypto session release isakmp-lost-time <継続時間>
no crypto session release isakmp-lost-time [<継続時間 >]
```

### crypto session release reset acct-stop-send
- mode: `config`
```config
crypto session release reset acct-stop-send
no crypto session release reset acct-stop-send
```

### crypto session release reset delete-send
- mode: `config`
```config
crypto session release reset delete-send
no crypto session release reset delete-send
```

### crypto session release reset delay <SA削除数 >
- mode: `config`
```config
crypto session release reset delay <SA削除数 >
no crypto session release reset delay [<SA削除数>]
```

### command_74
- mode: `config`
```config
crypto session release session-time < セッション生存時間 >
no crypto session release session-time
```

### command_75
- mode: `config`
```config
crypto isakmp log {sa [detail] | session [detail] | negotiation-fail [detail] | gsa}
no crypto isakmp log {sa [detail] | session [detail] | negotiation-fail [detail] | gsa}
```

### command_76
- mode: `config`
```config
crypto ipsec group-security policy < マルチポイント SA ポリシー名>
no crypto ipsec group-security policy < マルチポイント SA ポリシー名 >
```

### crypto ipsec group-security vendor-id <ベンダー ID>
- mode: `config`
```config
crypto ipsec group-security vendor-id <ベンダー ID>
no crypto ipsec group-security vendor-id [<ベンダーID>]
```

### command_78
- mode: `config`
```config
crypto group-security server ha ack-msg-timeout <応答タイムアウト時間 >
no crypto group-security server ha ack-msg-timeout [<応答タイムアウト時間>]
```

### command_79
- mode: `config`
```config
crypto group-security server ha init-timeout < タイムアウト時間>
no crypto group-security server ha init-timeout [< タイムアウト時間 >]
```

### command_80
- mode: `config`
```config
crypto group-security server ha keepalive-interval <送信間隔 >
no crypto group-security server ha keepalive-interval [<送信間隔>]
```

