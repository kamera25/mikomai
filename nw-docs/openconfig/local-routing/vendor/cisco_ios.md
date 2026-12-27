---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: local-routing-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst / ISR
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
- cisco_ios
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
constraints:
- id: cisco-static-ad-range
  kind: param_range
  severity: error
  when: ip route\s+\S+\s+\S+\s+\S+\s+(\d+)
  min: 1
  max: 255
  reason: Administrative Distance は 1..255 の範囲であること
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: local-routing | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol[identifier=STATIC]/static-routes/static]
[ParentIndex: openconfig/local-routing/INDEX.md]

# cisco_ios — Local & Static Routing IR

## 共通概念
- スタティックルート・デフォルトルートの登録とネクストホップ指定

## パラメータ制約
- `prefix`: type=ipv4, required
- `mask`: type=ipv4_mask, required
- `next_hop`: type=ipv4, required

## 制約ルール (IR Validation)
- [error] `cisco-static-ad-range` (param_range): when `ip route\s+\S+\s+\S+\s+\S+\s+(\d+)` — Administrative Distance は 1..255 の範囲であること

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
