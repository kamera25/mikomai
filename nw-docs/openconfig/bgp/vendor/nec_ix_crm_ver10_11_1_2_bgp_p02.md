---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-nec_ix-crm_ver10_11_1_2-bgp_p02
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
- network
- originate-default
- redistribute
- redistribute-internal
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# NEC UNIVERGE IX Border Gateway Protocol (BGP) / BGP [2/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: BGP [2/3]

## コマンドテンプレート
### network PREFIX/PREFIX-LENGTH
- mode: `config`
```config
network PREFIX/PREFIX-LENGTH
no network PREFIX/PREFIX-LENGTH
```

### originate-default [always]
- mode: `config`
```config
originate-default [always]
no originate-default [always]
```

### redistribute PROTOCOL [PROCID]
- mode: `config`
```config
redistribute PROTOCOL [PROCID]
```

### redistribute-internal
- mode: `config`
```config
redistribute-internal
no redistribute-internal
```

### router bgp ASNUMBER
- mode: `config-router`
```config
router bgp ASNUMBER
no router bgp ASNUMBER
```

### router-id ROUTER-ID
- mode: `config`
```config
router-id ROUTER-ID
no router-id [ROUTER-ID]
```

### timers KEEPALIVE-TIME HOLD-TIME
- mode: `config`
```config
timers KEEPALIVE-TIME HOLD-TIME
no timers [KEEPALIVE-TIME HOLD-TIME]
```

### vrf VRFNAME
- mode: `config`
```config
vrf VRFNAME
no vrf VRFNAME
```

### show ip bgp [ ADDRESS/MASKLENGTH ]
- mode: `exec`
```config
show ip bgp [ ADDRESS/MASKLENGTH ]
show ip bgp [ vrf VRFNAME ]
```

### show ip bgp neighbors [ detail ]
- mode: `exec`
```config
show ip bgp neighbors [ detail ]
show ip bgp neighbors ADDRESS [ advertised-
routes | received-routes | routes | detail ]
show ip bgp neighbors vrf VRFNAME [ detail ]
show ip bgp neighbors vrf VRFNAME ADDRESS
```

### show ip bgp paths
- mode: `exec`
```config
show ip bgp paths
```

### show ip bgp summary [ vrf VRFNAME | all ]
- mode: `exec`
```config
show ip bgp summary [ vrf VRFNAME | all ]
```

### clear ip bgp [ vrf VRFNAME ] { ADDRESS |
- mode: `config`
```config
clear ip bgp [ vrf VRFNAME ] { ADDRESS |
ASNUMBER | * } [ DIRECTION ]
clear ip bgp all [ DIRECTION ]
```

### address-family ipv4 distribute-list NAME
- mode: `config`
```config
address-family ipv4 distribute-list NAME
DIRECTION
no address-family ipv4 distribute-list NAME
DIRECTION
```

### address-family ipv4 next-hop-self
- mode: `config`
```config
address-family ipv4 next-hop-self
no address-family ipv4 next-hop-self
```

### address-family ipv4 route-map NAME
- mode: `config`
```config
address-family ipv4 route-map NAME
DIRECTION
no address-family ipv4 route-map NAME
DIRECTION
```

### address-family ipv4 send-default
- mode: `config`
```config
address-family ipv4 send-default
no address-family ipv4 send-default
10-69
```

### advertisement-interval INTERVAL
- mode: `config`
```config
advertisement-interval INTERVAL
no advertisement-interval
```

### connect-interval INTERVAL
- mode: `config`
```config
connect-interval INTERVAL
no connect-interval
```

### ebgp-multihop TTL
- mode: `config`
```config
ebgp-multihop TTL
no ebgp-multihop
```

### listen range ADDRESS/MASKLENGTH
- mode: `config`
```config
listen range ADDRESS/MASKLENGTH
```

### neighbor ADDRESS [remote-as ASNUMBER]
- mode: `config`
```config
neighbor ADDRESS [remote-as ASNUMBER]
no neighbor ADDRESS
```

### passive
- mode: `config`
```config
passive
no passive
```

### password PASSWORD
- mode: `config`
```config
password PASSWORD
no password
```

### peer-group PEER-GROUP-NAME remote-as
- mode: `config`
```config
peer-group PEER-GROUP-NAME remote-as
ASNUMBER
no peer-group PEER-GROUP-NAME
```

