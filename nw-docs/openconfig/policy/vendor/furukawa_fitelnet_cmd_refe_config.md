---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: policy-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: policy
category: configuration
command_type: configure
openconfig_paths:
- /routing-policy
yang_modules:
- policy/openconfig-policy-types.yang
- policy/openconfig-routing-policy.yang
parent_index: openconfig/policy/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- policy
- furukawa_fitelnet
- routing-policy
- route-map
- prefix-list
- prefix-set
- community
- furukawa
- fitelnet
- routing
- cmd
- refe
- config
- continue
- match
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: policy | Mode: repo]
[OpenConfig: /routing-policy]
[ParentIndex: openconfig/policy/INDEX.md]

# Furukawa Fitelnet Routing Policy (cmd refe config)

## 共通概念
- OpenConfig領域: Routing Policy (/routing-policy)
- 抽出コマンドテンプレート数: 28, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
route-map <route-map名 > {permit | deny} < シーケンス番号 >
no route-map <route-map名> {{permit | deny} < シーケンス番号 > | *}
```

### continue [< シーケンス番号>]
- mode: `config`
```config
continue [< シーケンス番号>]
no continue [< シーケンス番号 >]
354
```

### match as-path < アクセスリスト名 >
- mode: `config`
```config
match as-path < アクセスリスト名 >
no match as-path [< アクセスリスト名 >]
```

### match community {< コミュニティリスト番号>|< コミュニティリスト名 >}
- mode: `config`
```config
match community {< コミュニティリスト番号>|< コミュニティリスト名 >}
no match community [< コミュニティリスト番号>|< コミュニティリスト名 >]
```

### command_5
- mode: `config`
```config
match extcommunity {<拡張コミュニティリスト番号 >|<拡張コミュニティリスト名 >}
no match extcommunity [<拡張コミュニティリスト番号 >|<拡張コミュニティリスト名 >]
356
```

### match interface < インタフェース名> < インタフェース番号>
- mode: `config-if`
```config
match interface < インタフェース名> < インタフェース番号>
no match interface < インタフェース名> [< インタフェース番号>]
```

### command_7
- mode: `config`
```config
match ip address {< アクセスリスト番号> | prefix-list < プレフィックスリスト名>}
no match ip address [< アクセスリスト番号> | prefix-list [< プレフィックスリスト名 >]]
```

### command_8
- mode: `config`
```config
match ip next-hop {< アクセスリスト番号 > | prefix-list < プレフィックスリスト名>}
no match ip next-hop [< アクセスリスト番号 > | prefix-list [< プレフィックスリスト名 >]]
```

### command_9
- mode: `config`
```config
match ipv6 address {< アクセスリスト番号> | prefix-list < プレフィックスリスト名>}
no match ipv6 address {< アクセスリスト番号 > | prefix-list < プレフィックスリスト名>}
359
```

### match ipv6 next-hop <Next-hop アドレス >
- mode: `config`
```config
match ipv6 next-hop <Next-hop アドレス >
no match ipv6 next-hop <Next-hop アドレス >
```

### match metric < メトリック値>
- mode: `config`
```config
match metric < メトリック値>
no match metric [< メトリック値>]
```

### match origin <ORIGIN属性>
- mode: `config`
```config
match origin <ORIGIN属性>
no match origin [<ORIGIN属性>]
361
```

### match route-type external {type-1 | type-2}
- mode: `config`
```config
match route-type external {type-1 | type-2}
no match route-type external [type-1 | type-2]
```

### match tag < タグ値 >
- mode: `config`
```config
match tag < タグ値 >
no match tag [< タグ値>]
```

### set aggregator as <AS番号 > <AGGREGATOR属性>
- mode: `config`
```config
set aggregator as <AS番号 > <AGGREGATOR属性>
no set aggregator as [<AS番号> <AGGREGATOR 属性>]
363
```

### set as-path prepend <AS番号 >
- mode: `config`
```config
set as-path prepend <AS番号 >
no set as-path prepend [<AS番号 >]
```

### set atomic-aggregate
- mode: `config`
```config
set atomic-aggregate
no set atomic-aggregate
```

### set community [additive] < コミュニティ属性値>
- mode: `config`
```config
set community [additive] < コミュニティ属性値>
no set community [additive] [< コミュニティ属性値>]
365
```

### command_19
- mode: `config`
```config
set extcommunity {rt | soo} [additive] {<RT値> | <SOO 属性値>}
no set extcommunity {rt | soo} [additive] [<RT値> | <SOO 属性値>]
366
```

### set ip next-hop <Next-hop アドレス >
- mode: `config`
```config
set ip next-hop <Next-hop アドレス >
no set ip next-hop [<Next-hop アドレス >]
```

### command_21
- mode: `config`
```config
set ipv6 next-hop {global | local} <Next-hop アドレス >
no set ipv6 next-hop {global | local} [<Next-hop アドレス >]
```

### set local-preference <LOCAL-PREF値>
- mode: `config`
```config
set local-preference <LOCAL-PREF値>
no set local-preference [<LOCAL-PREF値>]
```

### set metric < メトリック値>
- mode: `config`
```config
set metric < メトリック値>
no set metric [< メトリック値>]
```

### set metric-type {type-1 | type-2}
- mode: `config`
```config
set metric-type {type-1 | type-2}
no set metric-type [type-1 | type-2]
```

### set next-hop <Next-hop アドレス >
- mode: `config`
```config
set next-hop <Next-hop アドレス >
no set next-hop [<Next-hop アドレス >]
```

### set origin <ORIGIN属性>
- mode: `config`
```config
set origin <ORIGIN属性>
no set origin [<ORIGIN属性>]
```

### set originator-id <ORIGINATOR-ID属性>
- mode: `config`
```config
set originator-id <ORIGINATOR-ID属性>
no set originator-id [<ORIGINATOR-ID属性 >]
```

### set weight <weight値>
- mode: `config`
```config
set weight <weight値>
no set weight [<weight値>]
```

