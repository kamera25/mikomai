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
- ip
- no
- ipv6
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# Furukawa Fitelnet Active Probes (Ping / Traceroute) (cmd refe config)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
ip route < ネットワークアドレス > < ネットマスク > {<Next-hop> | dhcp <DHCP クライアントインタフェース名>
```

### command_2
- mode: `config`
```config
no ip route < ネットワークアドレス > < ネットマスク > {<Next-hop> | dhcp <DHCP クライアントインタフェース名
```

### command_3
- mode: `config`
```config
ipv6 route < ネットワークアドレス >/< プレフィックス長> {<Next-hop> | dhcp <DHCP クライアントインタフェー
```

### command_4
- mode: `config`
```config
no ipv6 route <ネットワークアドレス>/<プレフィックス長> {<Next-hop> | dhcp <DHCP クライアントインタフェー
```

