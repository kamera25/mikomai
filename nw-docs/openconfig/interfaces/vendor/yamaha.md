---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300 RTX830
domain: interfaces
category: configuration
command_type: ir_reference
openconfig_paths:
- /interfaces/interface/config
- /interfaces/interface/subinterfaces/subinterface/ipv4/addresses/address
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- no shutdown
- subinterface
- description
- ethernet
- loopback
- tunnel
- gre
- poe
- 802.1x
- lan1
- lan2
- gigaethernet
- fastethernet
- インターフェース
- ipアドレス
- サブネットマスク
- 回線
- 有効化
- リンク
- ポート
- mtu
- トンネル
- yamaha
parameters:
- name: interface_name
  type: string
  required: true
  example: lan1
- name: ip_address
  type: ipv4
  required: true
- name: prefix_len
  type: int
  required: true
  min: 0
  max: 32
constraints:
- id: yamaha-if-prefix-range
  kind: param_range
  severity: error
  when: ip\s+lan\d+\s+address\s+(?:\d{1,3}\.){3}\d{1,3}/(\d+)
  min: 0
  max: 32
  reason: IPv4 プレフィックス長は 0..32 の範囲で指定すること
- id: yamaha-if-dhcp-vs-static
  kind: conflicts_with
  severity: error
  when: ip\s+lan\d+\s+address\s+dhcp
  target: ip\s+lan\d+\s+address\s+\d{1,3}\.
  reason: 同一LANの dhcp と固定IPアドレス指定は排他
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface/config, /interfaces/interface/subinterfaces/subinterface/ipv4/addresses/address]
[ParentIndex: openconfig/interfaces/INDEX.md]

# yamaha — Interfaces & IP Addressing IR

## 共通概念
- lan1/lan2/wan等の論理ポート名でIPv4アドレスを設定
- 状態確認は show status <interface>

## パラメータ制約
- `interface_name`: type=string, required
- `ip_address`: type=ipv4, required
- `prefix_len`: type=int, required, range=0..32

## 制約ルール (IR Validation)
- [error] `yamaha-if-prefix-range` (param_range): when `ip\s+lan\d+\s+address\s+(?:\d{1,3}\.){3}\d{1,3}/(\d+)` — IPv4 プレフィックス長は 0..32 の範囲で指定すること
- [error] `yamaha-if-dhcp-vs-static` (conflicts_with): when `ip\s+lan\d+\s+address\s+dhcp` -> `ip\s+lan\d+\s+address\s+\d{1,3}\.` — 同一LANの dhcp と固定IPアドレス指定は排他

## コマンドテンプレート
### IPv4アドレス設定
- mode: `admin_config`
```config
ip {{interface_name}} address {{ip_address}}/{{prefix_len}}
```

### 状態確認
- mode: `exec`
```config
show status {{interface_name}}
```
