---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst / ISR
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
- cisco_ios
parameters:
- name: interface_name
  type: string
  required: true
  example: GigabitEthernet0/1
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: subnet_mask
  type: ipv4_mask
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: mtu
  type: int
  required: false
  min: 68
  max: 9216
constraints:
- id: cisco-if-ip-vs-switchport
  kind: conflicts_with
  severity: error
  when: ^\s*ip address\s+
  target: ^\s*switchport\b
  reason: L2 switchport 有効インターフェースでは ip address を設定できない（先に no switchport が必要）
- id: cisco-if-mtu-range
  kind: param_range
  severity: error
  when: ^\s*mtu\s+(\d+)
  min: 68
  max: 9216
  reason: MTU 値は 68..9216 の範囲で指定すること
- id: cisco-if-shut-vs-noshut
  kind: conflicts_with
  severity: warning
  when: ^\s*shutdown\s*$
  target: ^\s*no shutdown\s*$
  reason: 同一設定案内に shutdown と no shutdown が混在
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface/config, /interfaces/interface/subinterfaces/subinterface/ipv4/addresses/address]
[ParentIndex: openconfig/interfaces/INDEX.md]

# cisco_ios — Interfaces & IP Addressing IR

## 共通概念
- L3インターフェースのIPv4設定および管理状態(up/down)の制御
- L2スイッチポート機能(switchport)とL3 IPアドレス設定は排他

## パラメータ制約
- `interface_name`: type=string, required
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `subnet_mask`: type=ipv4_mask, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `mtu`: type=int, range=68..9216

## 制約ルール (IR Validation)
- [error] `cisco-if-ip-vs-switchport` (conflicts_with): when `^\s*ip address\s+` -> `^\s*switchport\b` — L2 switchport 有効インターフェースでは ip address を設定できない（先に no switchport が必要）
- [error] `cisco-if-mtu-range` (param_range): when `^\s*mtu\s+(\d+)` — MTU 値は 68..9216 の範囲で指定すること
- [warning] `cisco-if-shut-vs-noshut` (conflicts_with): when `^\s*shutdown\s*$` -> `^\s*no shutdown\s*$` — 同一設定案内に shutdown と no shutdown が混在

## コマンドテンプレート
### IPv4アドレス設定と有効化
- mode: `config-if`
```config
interface {{interface_name}}
 ip address {{ip_address}} {{subnet_mask}}
 no shutdown
```

### 状態確認
- mode: `exec`
```config
show ip interface brief
show interfaces {{interface_name}}
```
