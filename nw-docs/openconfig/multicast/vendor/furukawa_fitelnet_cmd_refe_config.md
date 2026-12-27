---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: multicast-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: multicast
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/pim
yang_modules:
- multicast/openconfig-igmp-types.yang
- multicast/openconfig-igmp.yang
- multicast/openconfig-pim-types.yang
- multicast/openconfig-pim.yang
parent_index: openconfig/multicast/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- multicast
- furukawa_fitelnet
- pim
- igmp
- rendezvous-point
- マルチキャスト
- furukawa
- fitelnet
- cmd
- refe
- config
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: multicast | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/pim]
[ParentIndex: openconfig/multicast/INDEX.md]

# Furukawa Fitelnet Multicast (PIM / IGMP) (cmd refe config)

## 共通概念
- OpenConfig領域: Multicast (PIM / IGMP) (/network-instances/network-instance/protocols/protocol/pim)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0

## コマンドテンプレート
### ip multicast-routing proxy
- mode: `config`
```config
ip multicast-routing proxy
no ip multicast-routing [proxy]
```

### ip igmp proxy [track < トラック番号 >]
- mode: `config`
```config
ip igmp proxy [track < トラック番号 >]
no ip igmp proxy [track < トラック番号>]
```

### command_3
- mode: `config`
```config
ip igmp proxy-group < アクセスリスト番号> upstream < インタフェース名> < インタフェース番号> [seq <優先度>]
no ip igmp proxy-group <アクセスリスト番号> [upstream <インタフェース名> <インタフェース番号> [seq <優先度>]
```

### ip igmp query-interval <送信間隔>
- mode: `config`
```config
ip igmp query-interval <送信間隔>
no ip igmp query-interval [<送信間隔 >]
```

### ip igmp querier-timeout <生存タイマ時間>
- mode: `config`
```config
ip igmp querier-timeout <生存タイマ時間>
no ip igmp querier-timeout [<生存タイマ時間 >]
```

### command_6
- mode: `config`
```config
ip igmp query-max-response-time [dsec] <最大応答待ち時間>
no ip igmp query-max-response-time [[dsec] <最大応答待ち時間 >]
938
```

### ip igmp static-group < グループアドレス >
- mode: `config`
```config
ip igmp static-group < グループアドレス >
no ip igmp static-group < グループアドレス >
```

### ip igmp group-membership-timeout <保持時間>
- mode: `config`
```config
ip igmp group-membership-timeout <保持時間>
no ip igmp group-membership-timeout [<保持時間 >]
```

### ip igmp fast-leave
- mode: `config`
```config
ip igmp fast-leave
no ip igmp fast-leave
```

### command_10
- mode: `config`
```config
ip igmp last-membership-query-interval [dsec] <待機時間 >
no ip igmp last-membership-query-interval [[dsec] <待機時間>]
```

