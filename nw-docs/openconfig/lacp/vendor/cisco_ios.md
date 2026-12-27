---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: lacp-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst
domain: lacp
category: configuration
command_type: ir_reference
openconfig_paths:
- /lacp/interfaces/interface
yang_modules:
- lacp/openconfig-lacp.yang
parent_index: openconfig/lacp/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- lacp
- lag
- port-channel
- etherchannel
- bundle
- link aggregation
- チャネルグループ
- 束ね
- リンクアグリゲーション
- cisco_ios
parameters: []
constraints:
- id: cisco-lacp-mode-conflict
  kind: conflicts_with
  severity: error
  when: channel-group\s+\d+\s+mode\s+on
  target: channel-group\s+\d+\s+mode\s+(?:active|passive)
  reason: LACP mode on(静的) と active/passive(動的) は併用不可
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: lacp | Mode: repo]
[OpenConfig: /lacp/interfaces/interface]
[ParentIndex: openconfig/lacp/INDEX.md]

# cisco_ios — Link Aggregation Control Protocol (LACP) IR

## 共通概念
- LACP(active/passive)とonモードの排他

## 制約ルール (IR Validation)
- [error] `cisco-lacp-mode-conflict` (conflicts_with): when `channel-group\s+\d+\s+mode\s+on` -> `channel-group\s+\d+\s+mode\s+(?:active|passive)` — LACP mode on(静的) と active/passive(動的) は併用不可

## コマンドテンプレート
### LACP設定
- mode: `config-if`
```config
channel-group {{group_id}} mode active
```
