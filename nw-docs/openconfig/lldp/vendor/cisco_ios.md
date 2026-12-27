---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: lldp-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: Catalyst / ISR
domain: lldp
category: operational
command_type: ir_reference
openconfig_paths:
- /lldp/interfaces/interface
yang_modules:
- lldp/openconfig-lldp-types.yang
- lldp/openconfig-lldp.yang
parent_index: openconfig/lldp/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- lldp
- cdp
- neighbor
- 隣接
- 探索
- cisco_ios
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: lldp | Mode: repo]
[OpenConfig: /lldp/interfaces/interface]
[ParentIndex: openconfig/lldp/INDEX.md]

# cisco_ios — Link Layer Discovery Protocol (LLDP) IR

## 共通概念
- LLDP/CDP隣接探索

## コマンドテンプレート
### 隣接確認
- mode: `exec`
```config
show lldp neighbors
show cdp neighbors
```
