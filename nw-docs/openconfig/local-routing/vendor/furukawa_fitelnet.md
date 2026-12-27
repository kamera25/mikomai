---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-furukawa_fitelnet
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 FX201 FX310
domain: local-routing
category: configuration
command_type: ir_reference
openconfig_paths:
- /network-instances/network-instance/protocols/protocol[identifier=STATIC]/static-routes/static
yang_modules:
- local-routing/openconfig-local-routing-network-instance.yang
- local-routing/openconfig-local-routing.yang
parent_index: openconfig/local-routing/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- static route
- ip route
- default route
- next-hop
- gateway
- aggregate
- local-routing
- スタティックルート
- 静的経路
- デフォルトルート
- ゲートウェイ
- 経路
- furukawa_fitelnet
parameters:
- name: prefix
  type: ipv4
  required: true
- name: mask
  type: ipv4_mask
  required: true
- name: next_hop
  type: ipv4
  required: true
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=STATIC]/static-routes/static]
[ParentIndex: openconfig/local-routing/INDEX.md]

# furukawa_fitelnet — Local & Static Routing IR

## 共通概念
- Fitelnetでの静的経路登録および経路表確認

## パラメータ制約
- `prefix`: type=ipv4, required
- `mask`: type=ipv4_mask, required
- `next_hop`: type=ipv4, required

## コマンドテンプレート
### スタティックルート
- mode: `config`
```config
ip route {{prefix}} {{mask}} {{next_hop}}
```

### 経路確認
- mode: `exec`
```config
show ip route
```
