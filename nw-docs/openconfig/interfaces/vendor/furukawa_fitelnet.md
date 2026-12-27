---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-furukawa_fitelnet
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 FX201 FX310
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
- furukawa_fitelnet
parameters:
- name: interface_num
  type: string
  required: true
  pattern: ^\d+/\d+$
  example: 1/1
- name: ip_address
  type: ipv4
  required: true
- name: prefix_len
  type: int
  required: true
  min: 0
  max: 32
constraints:
- id: fitelnet-if-num-format
  kind: param_pattern
  severity: error
  when: interface\s+GigaEthernet\s+([^\s.]+)
  target: ^\d+/\d+$
  reason: 'Fitelnet GigaEthernet 番号は スラッシュ形式(例: 1/1) で指定すること'
- id: fitelnet-if-ip-vs-channel-group
  kind: conflicts_with
  severity: warning
  when: ^\s*ip address\s+
  target: ^\s*channel-group\s+
  reason: L2チャネルグループ所属ポート上での直接IP設定は意図通り動作しない場合がある
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface/config, /interfaces/interface/subinterfaces/subinterface/ipv4/addresses/address]
[ParentIndex: openconfig/interfaces/INDEX.md]

# furukawa_fitelnet — Interfaces & IP Addressing IR

## 共通概念
- 物理ポート番号はスラッシュ区切り(例: 1/1)で指定し分割しない
- IPv4アドレスと管理状態の制御およびインターフェース状態確認

## パラメータ制約
- `interface_num`: type=string, required, pattern=`^\d+/\d+$`
- `ip_address`: type=ipv4, required
- `prefix_len`: type=int, required, range=0..32

## 制約ルール (IR Validation)
- [error] `fitelnet-if-num-format` (param_pattern): when `interface\s+GigaEthernet\s+([^\s.]+)` -> `^\d+/\d+$` — Fitelnet GigaEthernet 番号は スラッシュ形式(例: 1/1) で指定すること
- [warning] `fitelnet-if-ip-vs-channel-group` (conflicts_with): when `^\s*ip address\s+` -> `^\s*channel-group\s+` — L2チャネルグループ所属ポート上での直接IP設定は意図通り動作しない場合がある

## コマンドテンプレート
### IPv4アドレス設定
- mode: `config-if`
```config
interface GigaEthernet {{interface_num}}
 ip address {{ip_address}}/{{prefix_len}}
 no shutdown
 exit
```

### インターフェース状態確認
- mode: `exec`
```config
show interface
```
