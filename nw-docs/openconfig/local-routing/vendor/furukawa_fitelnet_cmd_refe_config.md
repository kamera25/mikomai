---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: local-routing
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/static-routes
yang_modules:
- local-routing/openconfig-local-routing-network-instance.yang
- local-routing/openconfig-local-routing.yang
parent_index: openconfig/local-routing/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- local-routing
- furukawa_fitelnet
- static route
- ip route
- default route
- next-hop
- gateway
- aggregate
- furukawa
- fitelnet
- local
- static
- routing
- cmd
- refe
- config
- router
- vrf
- default-information
- default-metric
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/static-routes]
[ParentIndex: openconfig/local-routing/INDEX.md]

# Furukawa Fitelnet Local & Static Routing (cmd refe config)

## 共通概念
- OpenConfig領域: Local & Static Routing (/network-instances/network-instance/protocols/protocol/static-routes)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0

## コマンドテンプレート
### router rip
- mode: `config-router`
```config
router rip
no router rip
```

### vrf <VRF 名>
- mode: `config`
```config
vrf <VRF 名>
no vrf <VRF 名 >
```

### default-information originate
- mode: `config`
```config
default-information originate
no default-information originate
```

### default-metric < メトリック値>
- mode: `config`
```config
default-metric < メトリック値>
no default-metric [< メトリック値 >]
180
```

### command_5
- mode: `config`
```config
distance <ディスタンス値> [<IPv4 アドレス > < ネットマスク > [< アクセスリスト番号>]]
no distance <ディスタンス値 > [<IPv4 アドレス > < ネットマスク > [< アクセスリスト番号 >]]
```

### command_6
- mode: `config`
```config
distribute-list {prefix < プレフィックスリスト名 > | < アクセスリスト番号>} {in | out} [< インタフェース名 > < インタ
```

### ip rip authentication mode {md5 | text}
- mode: `config`
```config
ip rip authentication mode {md5 | text}
no ip rip authentication mode [md5 | text]
```

### ip rip authentication string <認証キーワード >
- mode: `config`
```config
ip rip authentication string <認証キーワード >
no ip rip authentication string <認証キーワード >
```

### no ip rip receive-packet
- mode: `config`
```config
no ip rip receive-packet
ip rip receive-packet
```

### no ip rip send-packet
- mode: `config`
```config
no ip rip send-packet
ip rip send-packet
```

### command_11
- mode: `config`
```config
ip rip split-horizon {enable | disable | poisoned}
no ip rip split-horizon
```

### maximum-prefix < プレフィックス数 >
- mode: `config`
```config
maximum-prefix < プレフィックス数 >
no maximum-prefix < プレフィックス数>
```

### neighbor <IPv4 アドレス >
- mode: `config`
```config
neighbor <IPv4 アドレス >
no neighbor <IPv4 アドレス >
```

### command_14
- mode: `config`
```config
network {< ネットワークアドレス > < ネットマスク > | < インタフェース名> < インタフェース番号 >}
no network {< ネットワークアドレス > < ネットマスク > | < インタフェース名 > < インタフェース番号>}
```

### command_15
- mode: `config`
```config
offset-list < アクセスリスト番号> {in | out} < メトリック値 > {< インタフェース名> < インタフェース番号 > | default}
no offset-list < アクセスリスト番号 > [{in | out} [< メトリック値 > [< インタフェース名> < インタフェース番号> |
default]]]
188
```

### passive-interface < インタフェース名 > < インタフェース番号>
- mode: `config-if`
```config
passive-interface < インタフェース名 > < インタフェース番号>
no passive-interface < インタフェース名> < インタフェース番号 >
```

### recv-buffer-size <受信バッファサイズ >
- mode: `config`
```config
recv-buffer-size <受信バッファサイズ >
no recv-buffer-size
```

### command_18
- mode: `config`
```config
redistribute { <再広告する経路情報> | isakmp sa-up { local-prot1 | local-prot2 } } [metric < メトリック値 >] [route-map
```

### command_19
- mode: `config`
```config
timers basic <定期送信間隔 > <経路情報を一時到達不能にするまでの時間> < 経路情報を削除するまでの時間 >
no timers basic
191
```

### ether-ip tunnel-profile <EtherIP プロファイル名 >
- mode: `config`
```config
ether-ip tunnel-profile <EtherIP プロファイル名 >
no ether-ip tunnel-profile <EtherIP プロファイル名>
```

### command_21
- mode: `config`
```config
l2-encapsulation map cos-dscp {<TOS値> | <Traffic-Class値>} {<TOS値> | <Traffic-Class値>} {<TOS値> | <Traffic-
```

### set mtu <MTU長 >
- mode: `config`
```config
set mtu <MTU長 >
no set mtu [<MTU長 >]
```

### command_23
- mode: `config`
```config
tunnel destination {<IP アドレス > | <宛先 FQDN> {v4|v6}}
no tunnel destination [<IP アドレス > | <宛先 FQDN> {v4|v6}]
```

### tunnel protection ipsec tunnel <tunnel番号 >
- mode: `config`
```config
tunnel protection ipsec tunnel <tunnel番号 >
no tunnel protection [ipsec tunnel <tunnel番号 >]
```

### command_25
- mode: `config`
```config
tunnel source {<IP アドレス >| < インタフェース名> < インタフェース番号>}
no tunnel source [<IP アドレス >|< インタフェース名> < インタフェース番号 >]
```

