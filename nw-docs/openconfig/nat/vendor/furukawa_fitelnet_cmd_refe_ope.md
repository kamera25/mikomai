---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: nat
category: configuration
command_type: configure
openconfig_paths:
- /nat
yang_modules:
- nat/openconfig-nat.yang
parent_index: openconfig/nat/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- nat
- furukawa_fitelnet
- napt
- pat
- masquerade
- ip nat
- translation
- furukawa
- fitelnet
- network
- address
- cmd
- refe
- ope
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: nat | Mode: repo]
[OpenConfig: /nat]
[ParentIndex: openconfig/nat/INDEX.md]

# Furukawa Fitelnet Network Address Translation (NAT) (cmd refe ope)

## 共通概念
- OpenConfig領域: Network Address Translation (NAT) (/nat)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0

## コマンドテンプレート
### clear ip nat acl statistics
- mode: `config`
```config
clear ip nat acl statistics
```

### command_2
- mode: `config`
```config
clear ip nat translation [ vrf <VRF名 > | < インタフェース名 > < インタフェース番号> | all ]
```

### command_3
- mode: `config`
```config
clear ip nat translation per-address statistics [vrf <VRF 名 >|all]
```

### command_4
- mode: `config`
```config
clear ip nat translation statistics [vrf <VRF 名 >|all]
439
```

### command_5
- mode: `exec`
```config
show ip nat acl [{< インタフェース名 > < インタフェース番号> | statistics}]
```

### command_6
- mode: `exec`
```config
show ip nat translation [ vrf <VRF名> | < インタフェース名> < インタフェース番号 > | all ] [verbose]
```

### command_7
- mode: `exec`
```config
show ip nat translation per-address statistics [vrf <VRF 名 >|all]
```

### command_8
- mode: `exec`
```config
show ip nat translation statistics [vrf <VRF 名>|all]
```

### clear map-e rule-get status
- mode: `config`
```config
clear map-e rule-get status
```

### show map-e rule-get status
- mode: `exec`
```config
show map-e rule-get status
```

### clear 46pp status
- mode: `config`
```config
clear 46pp status
```

### show 46pp status
- mode: `exec`
```config
show 46pp status
```

