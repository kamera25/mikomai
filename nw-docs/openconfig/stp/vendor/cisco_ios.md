---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: stp-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst
domain: stp
category: configuration
command_type: ir_reference
openconfig_paths:
- /stp/global
yang_modules:
- stp/openconfig-spanning-tree-types.yang
- stp/openconfig-spanning-tree.yang
parent_index: openconfig/stp/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- stp
- rstp
- mstp
- spanning-tree
- bpdu
- root bridge
- スパニングツリー
- ループ防止
- cisco_ios
parameters: []
constraints:
- id: cisco-stp-portfast-trunk-warn
  kind: non_functional_when
  severity: warning
  when: spanning-tree portfast\s*$
  target: switchport mode trunk
  reason: trunk ポート上では通常の spanning-tree portfast は機能しない（portfast trunk が必要）
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: stp | Mode: repo]
[OpenConfig: /stp/global]
[ParentIndex: openconfig/stp/INDEX.md]

# cisco_ios — Spanning Tree Protocol (STP) IR

## 共通概念
- STP/RSTP設定とPortFast注意条件

## 制約ルール (IR Validation)
- [warning] `cisco-stp-portfast-trunk-warn` (non_functional_when): when `spanning-tree portfast\s*$` -> `switchport mode trunk` — trunk ポート上では通常の spanning-tree portfast は機能しない（portfast trunk が必要）

## コマンドテンプレート
### Rapid-PVST
- mode: `config`
```config
spanning-tree mode rapid-pvst
```
