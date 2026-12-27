---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-nec_ix-crm_ver10_11_1_2-bgp_p03
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: bgp
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/bgp
yang_modules:
- bgp/openconfig-bgp-common-multiprotocol.yang
- bgp/openconfig-bgp-common-structure.yang
- bgp/openconfig-bgp-common.yang
- bgp/openconfig-bgp-errors.yang
- bgp/openconfig-bgp-global.yang
parent_index: openconfig/bgp/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- bgp
- nec_ix
- neighbor
- peer-group
- as-number
- route-reflector
- ebgp
- nec
- univerge
- border
- gateway
- protocol
- crm
- ver10
- route-reflector-client
- send-capability
- shutdown
- update-source
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# NEC UNIVERGE IX Border Gateway Protocol (BGP) / BGP [3/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 5, 制約ルール数: 0
- 章: BGP [3/3]

## コマンドテンプレート
### route-reflector-client
- mode: `config`
```config
route-reflector-client
no route-reflector-client
```

### send-capability [route-refresh] [multi-protocol]
- mode: `config`
```config
send-capability [route-refresh] [multi-protocol]
no send-capability [route-refresh] [multi-protocol]
```

### shutdown
- mode: `config`
```config
shutdown
no shutdown
```

### update-source INTERFACE
- mode: `config`
```config
update-source INTERFACE
no update-source
```

### show ip bgp peer-group PEER-GROUP-NAME
- mode: `exec`
```config
show ip bgp peer-group PEER-GROUP-NAME
```

