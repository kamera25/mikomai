---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-nec_ix-crm_ver10_11_1_2-ospfv3_p02
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: ospf
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/ospfv2
yang_modules:
- ospf/openconfig-ospf-area-interface.yang
- ospf/openconfig-ospf-area.yang
- ospf/openconfig-ospf-common.yang
- ospf/openconfig-ospf-global.yang
- ospf/openconfig-ospf-policy.yang
parent_index: openconfig/ospf/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- ospf
- nec_ix
- ospfv2
- ospfv3
- area
- router-id
- lsa
- nec
- univerge
- crm
- ver10
- show
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# NEC UNIVERGE IX OSPFv2 / OSPFv3 / OSPFv3 [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0
- 章: OSPFv3 [2/2]

## コマンドテンプレート
### show ipv6 ospf statistics
- mode: `exec`
```config
show ipv6 ospf statistics
```

### clear ipv6 ospf neighbor [A.B.C.D] [INTERFACE]
- mode: `config`
```config
clear ipv6 ospf neighbor [A.B.C.D] [INTERFACE]
```

### clear ipv6 ospf process [PID]
- mode: `config`
```config
clear ipv6 ospf process [PID]
```

### clear ipv6 ospf statistics
- mode: `config`
```config
clear ipv6 ospf statistics
```

