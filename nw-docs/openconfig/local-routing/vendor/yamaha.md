---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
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
- yamaha
parameters:
- name: network_cidr
  type: string
  required: true
- name: next_hop
  type: ipv4
  required: true
constraints:
- id: yamaha-route-gateway-required
  kind: requires
  severity: warning
  when: ^ip route\s+
  target: \bgateway\b
  reason: Yamaha ip route 構文では gateway の明示が必要
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=STATIC]/static-routes/static]
[ParentIndex: openconfig/local-routing/INDEX.md]

# yamaha — Local & Static Routing IR

## 共通概念
- Yamaha RTXでは gateway キーワードでネクストホップを指定

## パラメータ制約
- `network_cidr`: type=string, required
- `next_hop`: type=ipv4, required

## 制約ルール (IR Validation)
- [warning] `yamaha-route-gateway-required` (requires): when `^ip route\s+` -> `\bgateway\b` — Yamaha ip route 構文では gateway の明示が必要

## コマンドテンプレート
### スタティックルート
- mode: `admin_config`
```config
ip route {{network_cidr}} gateway {{next_hop}}
```

### 経路確認
- mode: `exec`
```config
show ip route
```
