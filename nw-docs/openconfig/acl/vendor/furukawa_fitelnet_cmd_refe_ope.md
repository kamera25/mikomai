---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: acl
category: configuration
command_type: configure
openconfig_paths:
- /acl
yang_modules:
- acl/openconfig-acl.yang
- acl/openconfig-icmpv4-types.yang
- acl/openconfig-icmpv6-types.yang
- acl/openconfig-packet-match-types.yang
- acl/openconfig-packet-match.yang
parent_index: openconfig/acl/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- acl
- furukawa_fitelnet
- access-list
- filter
- permit
- deny
- firewall
- furukawa
- fitelnet
- access
- control
- lists
- cmd
- refe
- ope
- clear
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# Furukawa Fitelnet Access Control Lists (ACL) (cmd refe ope)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 23, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### command_1
- mode: `config`
```config
clear access-lists statistics [< インタフェース名 > [< インタフェース番号> [{in |out} [< アクセスリスト番号 >|< アク
```

### command_2
- mode: `config`
```config
clear access-lists spi [< インタフェース名> < インタフェース番号 >]
310
```

### command_3
- mode: `config`
```config
clear access-lists statistics spi [< インタフェース名> < インタフェース番号 >]
```

### clear access-lists statistics spi summary
- mode: `config`
```config
clear access-lists statistics spi summary
```

### clear access-lists statistics to-host
- mode: `config`
```config
clear access-lists statistics to-host
```

### clear access-lists log statistics
- mode: `config`
```config
clear access-lists log statistics
312
```

### command_7
- mode: `config`
```config
clear access-lists statistics lan out [ { < アクセスリスト番号> | < アクセスリスト名> } ]
```

### command_8
- mode: `exec`
```config
show access-lists [ { < アクセスリスト番号> | < アクセスリスト名 > } ]
```

### command_9
- mode: `exec`
```config
show access-lists statistics [ < インタフェース名 > [ { in | out } [ { < アクセスリスト番号 > | < アクセスリスト名 > } ] ] ]
```

### command_10
- mode: `exec`
```config
show access-lists statistics spi [< インタフェース名 > [< インタフェース番号>]] [detail]
```

### show access-lists statistics spi summary
- mode: `exec`
```config
show access-lists statistics spi summary
```

### show access-lists statistics to-host [detail]
- mode: `exec`
```config
show access-lists statistics to-host [detail]
```

### show access-lists log statistics
- mode: `exec`
```config
show access-lists log statistics
```

### command_14
- mode: `exec`
```config
show access-lists statistics lan out [ { < アクセスリスト番号> | < アクセスリスト名> } ]
325
```

### show access-lists dynamic
- mode: `exec`
```config
show access-lists dynamic
```

### command_16
- mode: `exec`
```config
show ext-base filter <allowlist番号 > { summary | allowlist [ mac | ip | failed ]}
```

### show fqdn-list [fqdn-list番号]
- mode: `exec`
```config
show fqdn-list [fqdn-list番号]
329
```

### command_18
- mode: `config-if`
```config
clear macfilter interface [< インタフェース名> {< インタフェース番号>|vlan-id {<VLAN-ID値>|any}} [MAC アドレス ]]
```

### command_19
- mode: `config`
```config
clear macfilter statistics[< インタフェース名> {< インタフェース番号>|vlan-id {<VLAN-ID値>|any}} [MACアドレス ]]
331
```

### clear radius-group statistics [<認証グループ名>]
- mode: `config`
```config
clear radius-group statistics [<認証グループ名>]
```

### command_21
- mode: `exec`
```config
show macfilter interface [< インタフェース名> {< インタフェース番号>|vlan-id {<VLAN-ID値>|any}} [MAC アドレス ]]
```

### command_22
- mode: `exec`
```config
show macfilter statistics [< インタフェース名> {< インタフェース番号>|vlan-id {<VLAN-ID値>|any}} [MACアドレス ]]
```

### show radius-group [<認証グループ名>]
- mode: `exec`
```config
show radius-group [<認証グループ名>]
```

