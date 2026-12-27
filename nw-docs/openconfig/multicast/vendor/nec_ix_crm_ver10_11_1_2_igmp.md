---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: multicast-nec_ix-crm_ver10_11_1_2-igmp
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
- crm
- ver10
- igmp-snooping
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: multicast | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/pim]
[ParentIndex: openconfig/multicast/INDEX.md]

# NEC UNIVERGE IX Multicast (PIM / IGMP) / IGMP (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Multicast (PIM / IGMP) (/network-instances/network-instance/protocols/protocol/pim)
- 抽出コマンドテンプレート数: 13, 制約ルール数: 0
- 章: IGMP

## コマンドテンプレート
### igmp-snooping enable
- mode: `config`
```config
igmp-snooping enable
no igmp-snooping enable
```

### igmp-snooping group-member-interval TIME
- mode: `config`
```config
igmp-snooping group-member-interval TIME
no igmp-snooping group-member-interval
```

### igmp-snooping static MAC-ADDRESS
- mode: `config`
```config
igmp-snooping static MAC-ADDRESS
port PORT [PORT [ ... ]]
no igmp-snooping static MAC-ADDRESS
```

### ip igmp downstream
- mode: `config`
```config
ip igmp downstream
no ip igmp downstream
```

### ip igmp query-interval TIME
- mode: `config`
```config
ip igmp query-interval TIME
no ip igmp query-interval
```

### ip igmp query-max-response-time TIME
- mode: `config`
```config
ip igmp query-max-response-time TIME
no ip igmp query-max-response-time
```

### ip igmp static-group GROUP-ADDRESSHOP]
- mode: `config`
```config
ip igmp static-group GROUP-ADDRESSHOP]
no ip igmp static-group GROUP-ADDRESS
```

### ip igmp upstream
- mode: `config`
```config
ip igmp upstream
no ip igmp upstream
```

### ip igmp version VERSION [notify]
- mode: `config`
```config
ip igmp version VERSION [notify]
IGMP
no ip igmp version
```

### show igmp-snooping group
- mode: `exec`
```config
show igmp-snooping group
```

### show ip igmp group [INTERFACE]
- mode: `exec`
```config
show ip igmp group [INTERFACE]
```

### show ip igmp interface [INTERFACE]
- mode: `exec`
```config
show ip igmp interface [INTERFACE]
IGMP
```

### show ip igmp proxy-cache
- mode: `exec`
```config
show ip igmp proxy-cache
```

