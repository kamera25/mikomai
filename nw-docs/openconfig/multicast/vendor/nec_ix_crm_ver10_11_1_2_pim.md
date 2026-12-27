---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: multicast-nec_ix-crm_ver10_11_1_2-pim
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
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: multicast | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/pim]
[ParentIndex: openconfig/multicast/INDEX.md]

# NEC UNIVERGE IX Multicast (PIM / IGMP) / PIM (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Multicast (PIM / IGMP) (/network-instances/network-instance/protocols/protocol/pim)
- 抽出コマンドテンプレート数: 17, 制約ルール数: 0
- 章: PIM

## コマンドテンプレート
### ip pim accept-join-prune ACCESS-LIST-NAME
- mode: `config`
```config
ip pim accept-join-prune ACCESS-LIST-NAME
no ip pim accept-join-prune
```

### ip pim bsr-candidate BSR-INTERFACE [priority
- mode: `config-if`
```config
ip pim bsr-candidate BSR-INTERFACE [priority
PRIORITY] [hashlen HASHMASKLENGTH]
no ip pim bsr-candidate BSR-INTERFACE
```

### ip pim message-interval INTERVAL
- mode: `config`
```config
ip pim message-interval INTERVAL
no ip pim message-interval
```

### ip pim register-checksum
- mode: `config`
```config
ip pim register-checksum
no ip pim register-checksum
```

### ip pim register-rate-limit rate RATE burst BURST
- mode: `config`
```config
ip pim register-rate-limit rate RATE burst BURST
no ip pim register-rate-limit
```

### ip pim rp-address RP-ADDRESS [GROUP-
- mode: `config`
```config
ip pim rp-address RP-ADDRESS [GROUP-
ADDRESS/MASKLENGTH]
no ip pim rp-address [RP-ADDRESS [GROUP-
ADDRESS/MASKLENGTH]]
```

### ip pim rp-candidate RP-INTERFACE
- mode: `config`
```config
ip pim rp-candidate RP-INTERFACE
```

### ip pim rp-override
- mode: `config`
```config
ip pim rp-override
no ip pim rp-override
```

### ip pim sparse-mode
- mode: `config`
```config
ip pim sparse-mode
no ip pim sparse-mode
```

### show ip pim bsr
- mode: `exec`
```config
show ip pim bsr
```

### show ip pim database [ADDRESS] [detail]
- mode: `exec`
```config
show ip pim database [ADDRESS] [detail]
```

### show ip pim interface [INTERFACE]
- mode: `exec`
```config
show ip pim interface [INTERFACE]
```

### show ip pim neighbor [INTERFACE]
- mode: `exec`
```config
show ip pim neighbor [INTERFACE]
```

### show ip pim rp-map
- mode: `exec`
```config
show ip pim rp-map
```

### show ip pim statistics [INTERFACE]
- mode: `exec`
```config
show ip pim statistics [INTERFACE]
```

### clear ip pim process
- mode: `config`
```config
clear ip pim process
```

### clear ip pim statistics
- mode: `config`
```config
clear ip pim statistics
```

