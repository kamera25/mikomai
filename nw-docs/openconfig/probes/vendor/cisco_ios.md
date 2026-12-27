---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-cisco_ios
brand: cisco_ios
os_version: IOS-XE
target_model: All
domain: probes
category: operational
command_type: ir_reference
openconfig_paths:
- /probes
yang_modules:
- probes/openconfig-probes-types.yang
- probes/openconfig-probes.yang
parent_index: openconfig/probes/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- probe
- ping
- traceroute
- sla
- 疎通確認
- 疎通試験
- cisco_ios
parameters: []
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: cisco_ios | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# cisco_ios — Active Probes (Ping / Traceroute) IR

## 共通概念
- Ping/Tracerouteによる疎通確認

## コマンドテンプレート
### 疎通確認
- mode: `exec`
```config
ping {{target_ip}}
traceroute {{target_ip}}
```
