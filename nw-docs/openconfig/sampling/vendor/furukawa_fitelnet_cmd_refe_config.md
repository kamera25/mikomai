---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: sampling-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: sampling
category: operational
command_type: configure
openconfig_paths:
- /sampling
yang_modules:
- sampling/openconfig-sampling-sflow.yang
- sampling/openconfig-sampling.yang
parent_index: openconfig/sampling/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- sampling
- furukawa_fitelnet
- sflow
- netflow
- サンプリング
- furukawa
- fitelnet
- traffic
- cmd
- refe
- config
- sflow-agent
- collector
- source-interface
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: sampling | Mode: repo]
[OpenConfig: /sampling]
[ParentIndex: openconfig/sampling/INDEX.md]

# Furukawa Fitelnet Traffic Sampling (sFlow) (cmd refe config)

## 共通概念
- OpenConfig領域: Traffic Sampling (sFlow) (/sampling)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0

## コマンドテンプレート
### sflow-agent address <sFlow Agent のアドレス >
- mode: `config`
```config
sflow-agent address <sFlow Agent のアドレス >
no sflow-agent address [<sFlow Agent のアドレス >]
```

### sflow profile <sflow profile番号 >
- mode: `config`
```config
sflow profile <sflow profile番号 >
no sflow profile <sflow profile番号>
1163
```

### command_3
- mode: `config`
```config
collector address <{<collector アドレス >} [port < ポート番号 >] | local | f-rakunet [送信フローデータ数 ]>
no collector address <{<collector アドレス >} [port < ポート番号>] | local | f-rakunet [ 送信フローデータ数]>
```

### source-interface < インタフェース >
- mode: `config-if`
```config
source-interface < インタフェース >
no source-interface [< インタフェース >]
```

### max-sampled-size < パケットサイズ >
- mode: `config`
```config
max-sampled-size < パケットサイズ >
no max-sampled-size [< パケットサイズ >]
```

### max-datagram-size <最大データ長 >
- mode: `config`
```config
max-datagram-size <最大データ長 >
no max-datagram-size [<最大データ長>]
```

### command_7
- mode: `config-if`
```config
sflow interface < インタフェース > sflow-profile <sflow profile 番号 > {sampling-rate < サンプリングレート > [polling-
interval < ポーリング間隔>] | polling-interval < ポーリング間隔>}
no sflow interface < インタフェース > [sflow-profile <sflow profile 番号> {sampling-rate <サンプリングレート > [polling-
interval < ポーリング間隔>] | polling-interval < ポーリング間隔>}]
1167
```

### sflow app enable
- mode: `config`
```config
sflow app enable
no sflow app enable
```

