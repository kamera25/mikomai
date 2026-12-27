---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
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
- config
- router
- vrf
- tunnel
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/static-routes]
[ParentIndex: openconfig/local-routing/INDEX.md]

# Furukawa Fitelnet Local & Static Routing (cmd refe config)

## 共通概念
- OpenConfig領域: Local & Static Routing (/network-instances/network-instance/protocols/protocol/static-routes)
- 抽出コマンドテンプレート数: 5, 制約ルール数: 0

## コマンドテンプレート
### router rip
- mode: `config-router`
```config
router rip
no router rip
```

### vrf <VRF 名>
- mode: `config`
```config
vrf <VRF 名>
no vrf <VRF 名 >
```

### command_3
- mode: `config`
```config
tunnel destination {<IP アドレス > | <宛先 FQDN> {v4|v6}}
no tunnel destination [<IP アドレス > | <宛先 FQDN> {v4|v6}]
```

### tunnel protection ipsec tunnel <tunnel番号 >
- mode: `config`
```config
tunnel protection ipsec tunnel <tunnel番号 >
no tunnel protection [ipsec tunnel <tunnel番号 >]
```

### command_5
- mode: `config`
```config
tunnel source {<IP アドレス >| < インタフェース名> < インタフェース番号>}
no tunnel source [<IP アドレス >|< インタフェース名> < インタフェース番号 >]
```

