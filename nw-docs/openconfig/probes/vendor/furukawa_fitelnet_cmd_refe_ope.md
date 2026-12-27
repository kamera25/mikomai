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
- vrf
parameters:
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_2
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# Furukawa Fitelnet Active Probes (Ping / Traceroute) (cmd refe ope)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_2`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`

## コマンドテンプレート
### command_1
- mode: `config`
```config
ping [[ip|ipv6|-l] <宛先 > [source <送信元アドレス >] [repeat < 送信回数 >] [size <データサイズ >] [timeout < タイム
```

### command_2
- mode: `config`
```config
ping vrf <VRF名 > [<宛先> [source < 送信元アドレス >] [repeat <送信回数 >] [size <データサイズ >] [timeout < タ
```

### vrf ：VRF
- mode: `config`
```config
vrf ：VRF
```

### vrf ： VRF
- mode: `config`
```config
vrf ： VRF
```

### command_5
- mode: `config`
```config
traceroute to {{ip_address}} ({{ip_address_2}}), 64 hops max, 40 byte packets
```

### command_6
- mode: `config`
```config
traceroute to 2001:db8::2 (2001:db8::2), 64 hops max, 40 byte packets
```

### command_7
- mode: `config`
```config
traceroute to {{ip_address}} ({{ip_address_2}}), 30 hops max, 40 byte packets
```

### command_8
- mode: `config`
```config
traceroute to 2001:db8::2 (2001:db8::2), 30 hops max, 40 byte packets
```

### show sla status [profile <SLA プロファイル名>]
- mode: `exec`
```config
show sla status [profile <SLA プロファイル名>]
```

### show sla status
- mode: `exec`
```config
show sla status
```

### show sla statistics [profile <SLA プロファイル名>]
- mode: `exec`
```config
show sla statistics [profile <SLA プロファイル名>]
```

### show sla statistics
- mode: `exec`
```config
show sla statistics
```

### show sla dns status [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla dns status [<SLA プロトコルエントリー名>]
```

### show sla dns status
- mode: `exec`
```config
show sla dns status
```

### DNS Server Address : xxx.xxx.xxx.xxx
- mode: `config`
```config
DNS Server Address : xxx.xxx.xxx.xxx
DHCP : port-channel11
```

### DNS Server Address : xxxx:xx::x
- mode: `config`
```config
DNS Server Address : xxxx:xx::x
```

### show sla dns statistics [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla dns statistics [<SLA プロトコルエントリー名>]
```

### show sla dns statistics
- mode: `exec`
```config
show sla dns statistics
```

### show sla icmp status [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla icmp status [<SLA プロトコルエントリー名>]
```

### show sla icmp status
- mode: `exec`
```config
show sla icmp status
```

### show sla icmp statistics [<SLA プロトコルエントリー名>]
- mode: `exec`
```config
show sla icmp statistics [<SLA プロトコルエントリー名>]
```

### show sla icmp statistics
- mode: `exec`
```config
show sla icmp statistics
```

### show sla-track status [<SLA トラック名>]
- mode: `exec`
```config
show sla-track status [<SLA トラック名>]
```

### show sla-track status
- mode: `exec`
```config
show sla-track status
```

### show twamp server
- mode: `exec`
```config
show twamp server
```

