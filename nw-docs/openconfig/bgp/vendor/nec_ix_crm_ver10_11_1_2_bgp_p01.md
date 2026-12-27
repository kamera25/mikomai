---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-nec_ix-crm_ver10_11_1_2-bgp_p01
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
- address-family
- aggregate-address
- cluster-id
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# NEC UNIVERGE IX Border Gateway Protocol (BGP) / BGP [1/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: BGP [1/3]

## コマンドテンプレート
### address-family FAMILY [TYPE]
- mode: `config`
```config
address-family FAMILY [TYPE]
```

### aggregate-address PREFIX/PREFIX-LENGTH
- mode: `config`
```config
aggregate-address PREFIX/PREFIX-LENGTH
```

### bgp listen limit MAX-NUMBER
- mode: `config`
```config
bgp listen limit MAX-NUMBER
no bgp listen limit
```

### cluster-id CLUSTER-ID
- mode: `config`
```config
cluster-id CLUSTER-ID
no cluster-id [CLUSTER-ID]
```

### default-local-preference LOCAL_PREF
- mode: `config`
```config
default-local-preference LOCAL_PREF
no default-local-preference [LOCAL_PREF]
```

### default-metric METRIC
- mode: `config`
```config
default-metric METRIC
no default-metric [METRIC]
```

### distance [ebgp EXT] [ibgp INT]
- mode: `config`
```config
distance [ebgp EXT] [ibgp INT]
no distance [ebgp EXT] [ibgp INT]
```

### multipath MULTIPATH-COUNT [ ignore-igp-cost ]
- mode: `config`
```config
multipath MULTIPATH-COUNT [ ignore-igp-cost ]
```

### neighbor ADDRESS advertisement-interval
- mode: `config`
```config
neighbor ADDRESS advertisement-interval
INTERVAL
no neighbor ADDRESS advertisement-interval
```

### neighbor ADDRESS connect-interval INTERVAL
- mode: `config`
```config
neighbor ADDRESS connect-interval INTERVAL
no neighbor ADDRESS connect-interval
```

### neighbor ADDRESS description DESC
- mode: `config`
```config
neighbor ADDRESS description DESC
no neighbor ADDRESS description [DESC]
```

### neighbor ADDRESS distribute-list NAME
- mode: `config`
```config
neighbor ADDRESS distribute-list NAME
DIRECTION
no neighbor ADDRESS distribute-list NAME
DIRECTION
```

### neighbor ADDRESS ebgp-multihop TTL
- mode: `config`
```config
neighbor ADDRESS ebgp-multihop TTL
no neighbor ADDRESS ebgp-multihop [TTL]
```

### neighbor ADDRESS outgoing-interface
- mode: `config-if`
```config
neighbor ADDRESS outgoing-interface
INTERFACE [ NEXTHOP ]
no neighbor ADDRESS outgoing-interface
```

### neighbor ADDRESS next-hop-self
- mode: `config`
```config
neighbor ADDRESS next-hop-self
no neighbor ADDRESS next-hop-self
```

### neighbor ADDRESS passive
- mode: `config`
```config
neighbor ADDRESS passive
no neighbor ADDRESS passive
```

### neighbor ADDRESS password PASSWORD
- mode: `config`
```config
neighbor ADDRESS password PASSWORD
no neighbor ADDRESS password [PASSWORD]
```

### neighbor ADDRESS remote-as ASNUMBER
- mode: `config`
```config
neighbor ADDRESS remote-as ASNUMBER
no neighbor ADDRESS remote-as ASNUMBER
```

### neighbor ADDRESS route-map NAME
- mode: `config`
```config
neighbor ADDRESS route-map NAME
DIRECTION
no neighbor ADDRESS route-map NAME
DIRECTION
10-60
```

### neighbor ADDRESS route-reflector-client
- mode: `config`
```config
neighbor ADDRESS route-reflector-client
no neighbor ADDRESS route-reflector-client
```

### neighbor ADDRESS send-capability [route-
- mode: `config`
```config
neighbor ADDRESS send-capability [route-
refresh] [multi-protocol]
no neighbor ADDRESS send-capability [route-
refresh] [multi-protocol]
```

### neighbor ADDRESS send-default
- mode: `config`
```config
neighbor ADDRESS send-default
no neighbor ADDRESS send-default
```

### neighbor ADDRESS shutdown
- mode: `config`
```config
neighbor ADDRESS shutdown
no neighbor ADDRESS shutdown
```

### neighbor ADDRESS timers KEEPALIVE-TIME
- mode: `config`
```config
neighbor ADDRESS timers KEEPALIVE-TIME
HOLD-TIME
no neighbor ADDRESS timers [KEEPALIVE-
TIME HOLD-TIME]
```

### neighbor ADDRESS update-source INTERFACE
- mode: `config`
```config
neighbor ADDRESS update-source INTERFACE
no neighbor ADDRESS update-source
INTERFACE
```

