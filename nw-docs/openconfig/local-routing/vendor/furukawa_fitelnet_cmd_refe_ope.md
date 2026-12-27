---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: local-routing
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/static-routes
yang_modules:
- local-routing/openconfig-local-routing-network-instance.yang
- local-routing/openconfig-local-routing.yang
parent_index: openconfig/local-routing/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- local-routing
- furukawa_fitelnet
- static route
- ip route
- default route
- next-hop
- gateway
- aggregate
- furukawa
- fitelnet
- local
- static
- routing
- cmd
- refe
- ope
- show
- interface
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/static-routes]
[ParentIndex: openconfig/local-routing/INDEX.md]

# Furukawa Fitelnet Local & Static Routing (cmd refe ope)

## 共通概念
- OpenConfig領域: Local & Static Routing (/network-instances/network-instance/protocols/protocol/static-routes)
- 抽出コマンドテンプレート数: 5, 制約ルール数: 0

## コマンドテンプレート
### show ip rip [route]
- mode: `exec`
```config
show ip rip [route]
```

### show ip rip protocol
- mode: `exec`
```config
show ip rip protocol
```

### Interface Send Recv Key-chain
- mode: `config-if`
```config
Interface Send Recv Key-chain
```

### show monitor bgp peer
- mode: `exec`
```config
show monitor bgp peer
```

### VRF Peer address Peer status Notify to
- mode: `config`
```config
VRF Peer address Peer status Notify to
```

