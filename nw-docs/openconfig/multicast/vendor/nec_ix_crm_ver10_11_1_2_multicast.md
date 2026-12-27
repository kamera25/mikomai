---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: multicast-nec_ix-crm_ver10_11_1_2-multicast
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: multicast
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/pim
yang_modules:
- multicast/openconfig-igmp-types.yang
- multicast/openconfig-igmp.yang
- multicast/openconfig-pim-types.yang
- multicast/openconfig-pim.yang
parent_index: openconfig/multicast/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- multicast
- nec_ix
- pim
- igmp
- rendezvous-point
- マルチキャスト
- nec
- univerge
- ipv4マルチキャスト
- crm
- ver10
- downstream
- ip
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: multicast | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/pim]
[ParentIndex: openconfig/multicast/INDEX.md]

# NEC UNIVERGE IX Multicast (PIM / IGMP) / IPv4マルチキャスト (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Multicast (PIM / IGMP) (/network-instances/network-instance/protocols/protocol/pim)
- 抽出コマンドテンプレート数: 7, 制約ルール数: 0
- 章: IPv4マルチキャスト

## コマンドテンプレート
### downstream DOWNSTREAM-INTERFACE
- mode: `config`
```config
downstream DOWNSTREAM-INTERFACE
```

### ip mroute GROUP-ADDRESS UPSTREAM-
- mode: `config`
```config
ip mroute GROUP-ADDRESS UPSTREAM-
INTERFACE
no ip mroute GROUP-ADDRESS UPSTREAM-
INTERFACE
```

### ip multicast-routing
- mode: `config`
```config
ip multicast-routing
no ip multicast-routing
```

### show ip mcache [verbose]
- mode: `exec`
```config
show ip mcache [verbose]
11-3
```

### show ip mroute
- mode: `exec`
```config
show ip mroute
```

### clear ip mcache
- mode: `config`
```config
clear ip mcache
```

### clear ip mroute
- mode: `config`
```config
clear ip mroute
```

