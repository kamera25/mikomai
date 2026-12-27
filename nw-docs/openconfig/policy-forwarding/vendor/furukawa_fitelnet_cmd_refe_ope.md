---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: policy-forwarding-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: policy-forwarding
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/policy-forwarding
yang_modules:
- policy-forwarding/openconfig-pf-forwarding-policies.yang
- policy-forwarding/openconfig-pf-interfaces.yang
- policy-forwarding/openconfig-pf-path-groups.yang
- policy-forwarding/openconfig-pf-srte.yang
- policy-forwarding/openconfig-policy-forwarding.yang
parent_index: openconfig/policy-forwarding/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- policy-forwarding
- furukawa_fitelnet
- pbr
- policy-based routing
- srte
- ポリシーベース
- furukawa
- fitelnet
- policy-based
- forwarding
- cmd
- refe
- ope
- show
- class-map
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: policy-forwarding | Mode: repo]
[OpenConfig: /network-instances/network-instance/policy-forwarding]
[ParentIndex: openconfig/policy-forwarding/INDEX.md]

# Furukawa Fitelnet Policy-Based Forwarding (PBR) (cmd refe ope)

## 共通概念
- OpenConfig領域: Policy-Based Forwarding (PBR) (/network-instances/network-instance/policy-forwarding)
- 抽出コマンドテンプレート数: 9, 制約ルール数: 0

## コマンドテンプレート
### show class-map [<class-map名>]
- mode: `exec`
```config
show class-map [<class-map名>]
```

### class-map class-A
- mode: `config`
```config
class-map class-A
```

### show policy-route-map [<policy-route-map名 >]
- mode: `exec`
```config
show policy-route-map [<policy-route-map名 >]
```

### class-map acl
- mode: `config`
```config
class-map acl
```

### command_5
- mode: `exec`
```config
show policy-route [statistics] interface [< インタフェース名 > < インタフェース番号>]
```

### class-map class
- mode: `config`
```config
class-map class
```

### class-map class (invalid)
- mode: `config`
```config
class-map class (invalid)
```

### Interface
- mode: `config`
```config
Interface
```

### command_9
- mode: `exec`
```config
show policy-route local [statistics] [vrf [<VRF名>]]
```

