---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: openflow-nec_ix-crm_ver10_11_1_2-31_p02
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: openflow
category: reference
command_type: configure
openconfig_paths:
- /openflow
yang_modules:
- openflow/openconfig-openflow-types.yang
- openflow/openconfig-openflow.yang
parent_index: openconfig/openflow/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- openflow
- nec_ix
- sdn
- nec
- univerge
- openflow編
- crm
- ver10
- show
- clear
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: openflow | Mode: repo]
[OpenConfig: /openflow]
[ParentIndex: openconfig/openflow/INDEX.md]

# NEC UNIVERGE IX OpenFlow / 31. OpenFlow編 [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: OpenFlow (/openflow)
- 抽出コマンドテンプレート数: 3, 制約ルール数: 0
- 章: 31. OpenFlow編 [2/2]

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show openflow table [TABLE-ID]
- mode: `exec`
```config
show openflow table [TABLE-ID]
```

### clear openflow controller statistics
- mode: `config`
```config
clear openflow controller statistics
```

### clear openflow session
- mode: `config`
```config
clear openflow session
```

