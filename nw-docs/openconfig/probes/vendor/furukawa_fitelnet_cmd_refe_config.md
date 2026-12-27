---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: probes
category: operational
command_type: configure
openconfig_paths:
- /probes
yang_modules:
- probes/openconfig-probes-types.yang
- probes/openconfig-probes.yang
parent_index: openconfig/probes/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- probes
- furukawa_fitelnet
- probe
- ping
- traceroute
- sla
- 疎通確認
- 疎通試験
- furukawa
- fitelnet
- active
- cmd
- refe
- config
- protocol
- profile-status
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# Furukawa Fitelnet Active Probes (Ping / Traceroute) (cmd refe config)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 31, 制約ルール数: 0

## コマンドテンプレート
### sla profile <SLA プロファイル名>
- mode: `config`
```config
sla profile <SLA プロファイル名>
no sla profile <SLA プロファイル名>
```

### protocol {dns | icmp} <SLA プロトコルエントリー名>
- mode: `config`
```config
protocol {dns | icmp} <SLA プロトコルエントリー名>
no protocol {dns | icmp} [<SLA プロトコルエントリー名 >]
```

### profile-status delay-up < ガードタイム >
- mode: `config`
```config
profile-status delay-up < ガードタイム >
no profile-status delay-up [< ガードタイム >]
```

### profile-status match-all
- mode: `config`
```config
profile-status match-all
no profile-status match-all
```

### profile-status invert
- mode: `config`
```config
profile-status invert
no profile-status invert
1139
```

### sla protocol {dns | icmp} <SLA プロトコルエントリー名>
- mode: `config`
```config
sla protocol {dns | icmp} <SLA プロトコルエントリー名>
no sla protocol {dns | icmp} [<SLA プロトコルエントリー名 >]
```

### command_7
- mode: `config`
```config
server {<DNS サーバ IP アドレス > | dhcp {ipv4 | ipv6} [secondary] <DHCP クライアントインタフェース名> <DHCP
```

### source <送信元インターフェース名 > <送信元インターフェース番号>
- mode: `config`
```config
source <送信元インターフェース名 > <送信元インターフェース番号>
no source [<送信元インターフェース名 > <送信元インターフェース番号>]
```

### domain {ipv4|ipv6} < ドメイン名>
- mode: `config`
```config
domain {ipv4|ipv6} < ドメイン名>
no domain [{ipv4|ipv6} [< ドメイン名>]]
```

### command_10
- mode: `config`
```config
nexthop {<nexthop インタフェース名> <nexthop インタフェース番号> | dhcp {ipv4 | ipv6} <DHCP クライアントイン
```

### frequency <定期送信間隔 >
- mode: `config`
```config
frequency <定期送信間隔 >
no frequency [<定期送信間隔>]
```

### frequency dsec <定期送信間隔 >
- mode: `config`
```config
frequency dsec <定期送信間隔 >
no frequency [dsec <定期送信間隔>]
1146
```

### timeout <応答待ち時間 > [interval <送信間隔>]
- mode: `config`
```config
timeout <応答待ち時間 > [interval <送信間隔>]
no timeout [<応答待ち時間 > [interval <送信間隔>]]
```

### timeout dsec <応答待ち時間>
- mode: `config`
```config
timeout dsec <応答待ち時間>
no timeout [dsec <応答待ち時間> ]
```

### repeat <送信回数> [unstability < 連続失敗回数 >]]
- mode: `config`
```config
repeat <送信回数> [unstability < 連続失敗回数 >]]
no repeat [<送信回数 > [unstability <連続失敗回数 >]]
```

### dns-no-entry {success | failure}
- mode: `config`
```config
dns-no-entry {success | failure}
no dns-no-entry [{success | failure}]
1149
```

### peer < IP アドレス >
- mode: `config`
```config
peer < IP アドレス >
no peer [<IP アドレス > ]
```

### mode periodic
- mode: `config`
```config
mode periodic
no mode [periodic]
```

### loss < パケットロス検出回数> [unstability < 連続パケットロス回数 >]
- mode: `config`
```config
loss < パケットロス検出回数> [unstability < 連続パケットロス回数 >]
no loss [< パケットロス検出回数 > [unstability <連続パケットロス回数 >] ]
```

### threshold dsec < 遅延時間> times < 検出回数>
- mode: `config`
```config
threshold dsec < 遅延時間> times < 検出回数>
no threshold [dsec <遅延時間> times < 検出回数>]
1152
```

### period dsec <監視期間>
- mode: `config`
```config
period dsec <監視期間>
no period [dsec <監視期間>]
```

### ttl <TTL値>
- mode: `config`
```config
ttl <TTL値>
no ttl [<TTL値>]
```

### size { ipv4 <データサイズ > }
- mode: `config`
```config
size { ipv4 <データサイズ > }
no size [ ipv4 <データサイズ >]
```

### command_24
- mode: `config`
```config
ip route < ネットワークアドレス > < ネットマスク > {<Next-hop> | dhcp <DHCP クライアントインタフェース名>
<DHCP クライアントインタフェース番号> | < インターフェース名> < インターフェース番号 >} sla-track <SLA ト
```

### command_25
- mode: `config`
```config
ipv6 route < ネットワークアドレス >/< プレフィックス長> {<Next-hop> | dhcp <DHCP クライアントインタフェー
```

### command_26
- mode: `config`
```config
sla-track <SLA トラック名 > [match-all] profile <SLA プロファイル名 >
no sla-track <SLA トラック名> [[match-all] profile <SLA プロファイル名>]
```

### sla log detail
- mode: `config`
```config
sla log detail
no sla log detail
```

### twamp-server enable
- mode: `config`
```config
twamp-server enable
no twamp-server enable
```

### twamp-server light-port < port >
- mode: `config`
```config
twamp-server light-port < port >
no twamp-server light-port < port >
```

### twamp-server light-stateful
- mode: `config`
```config
twamp-server light-stateful
no twamp-server light-stateful
```

### twamp-server tunnel protection enable
- mode: `config`
```config
twamp-server tunnel protection enable
no twamp-server tunnel protection [enable]
```

