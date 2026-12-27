---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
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
- ope
- trace
- trace-icmp
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# Furukawa Fitelnet Active Probes (Ping / Traceroute) (cmd refe ope)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 15, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
ping [[ip|ipv6|-l] <宛先 > [source <送信元アドレス >] [repeat < 送信回数 >] [size <データサイズ >] [timeout < タイム
```

### command_2
- mode: `config`
```config
trace [ip|ipv6|vrf <VRF名>|-l] <宛先 > [ttl <TTL値>] [port < 宛先ポート番号>] [source < 送信元アドレス >] [timeout
```

### command_3
- mode: `config`
```config
trace-icmp {ip | ipv6 | vrf <VRF名>} <宛先> [ttl <TTL値>] [source <送信元アドレス >] [timeout < タイムアウト時間>]
```

### clear sla statistics [profile <SLA プロファイル名>]
- mode: `config`
```config
clear sla statistics [profile <SLA プロファイル名>]
```

### clear sla dns statistics [<SLA プロトコルエントリー名 >]
- mode: `config`
```config
clear sla dns statistics [<SLA プロトコルエントリー名 >]
745
```

### clear sla icmp statistics [<SLA プロトコルエントリー名 >]
- mode: `config`
```config
clear sla icmp statistics [<SLA プロトコルエントリー名 >]
```

### show sla status [profile <SLA プロファイル名>]
- mode: `exec`
```config
show sla status [profile <SLA プロファイル名>]
```

### show sla statistics [profile <SLA プロファイル名>]
- mode: `exec`
```config
show sla statistics [profile <SLA プロファイル名>]
```

### show sla dns status [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla dns status [<SLA プロトコルエントリー名>]
```

### show sla dns statistics [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla dns statistics [<SLA プロトコルエントリー名>]
```

### show sla icmp status [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla icmp status [<SLA プロトコルエントリー名>]
```

### show sla icmp statistics [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla icmp statistics [<SLA プロトコルエントリー名>]
754
```

### show sla-track status [<SLA トラック名>]
- mode: `exec`
```config
show sla-track status [<SLA トラック名>]
```

### clear twamp server
- mode: `config`
```config
clear twamp server
```

### show twamp server
- mode: `exec`
```config
show twamp server
```

