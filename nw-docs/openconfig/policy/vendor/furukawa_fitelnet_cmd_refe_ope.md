---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: policy-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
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
- ope
- show
- ospf
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: policy | Mode: repo]
[OpenConfig: /routing-policy]
[ParentIndex: openconfig/policy/INDEX.md]

# Furukawa Fitelnet Routing Policy (cmd refe ope)

## 共通概念
- OpenConfig領域: Routing Policy (/routing-policy)
- 抽出コマンドテンプレート数: 5, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `exec`
```config
show route-map [bgp | ospf [all | < プロセス番号 >] | ospf6 | rip] [<route-map名 >]
```

### ospf [all | < プロセス番
- mode: `config`
```config
ospf [all | < プロセス番
```

### route-map SET_METRIC, permit, sequence 10
- mode: `config`
```config
route-map SET_METRIC, permit, sequence 10
```

### OSPF Route-map:
- mode: `config`
```config
OSPF Route-map:
route-map SET_METRIC, permit, sequence 10
```

### BGP Route-map:
- mode: `config`
```config
BGP Route-map:
route-map SET_METRIC, permit, sequence 10
```

