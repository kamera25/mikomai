---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ipv4_p02
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: interfaces
category: configuration
command_type: configure
openconfig_paths:
- /interfaces/interface
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- interfaces
- nec_ix
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- nec
- univerge
- addressing
- crm
- ver10
- all
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / IPv4 [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 17, 制約ルール数: 0
- 章: IPv4 [2/2]

## コマンドテンプレート
### all ]
- mode: `config-if`
```config
all ]
show ip address [ INTERFACE | vrf VRFNAME |
```

### show ip cache [ verbose ] [ vrf VRFNAME | all ]
- mode: `exec`
```config
show ip cache [ verbose ] [ vrf VRFNAME | all ]
```

### show ip icmp rate-limit [ vrf VRFNAME ]
- mode: `exec`
```config
show ip icmp rate-limit [ vrf VRFNAME ]
```

### show ip local policy
- mode: `exec`
```config
show ip local policy
```

### show ip policy [INTERFACE]
- mode: `exec`
```config
show ip policy [INTERFACE]
```

### show ip protocols [ vrf VRFNAME | all ]
- mode: `exec`
```config
show ip protocols [ vrf VRFNAME | all ]
```

### show ip route [[ ADDRESS/MASKLENGTH ]
- mode: `exec`
```config
show ip route [[ ADDRESS/MASKLENGTH ]
```

### show ip static-routes [ vrf VRFNAME ]
- mode: `exec`
```config
show ip static-routes [ vrf VRFNAME ]
```

### show ip traffic [INTERFACE]
- mode: `exec`
```config
show ip traffic [INTERFACE]
```

### show ip ufs-cache [verbose] [entries ENTRIES]
- mode: `exec`
```config
show ip ufs-cache [verbose] [entries ENTRIES]
```

### show ip vrf [ VRFNAME ]
- mode: `exec`
```config
show ip vrf [ VRFNAME ]
```

### clear ip cache [ vrf VRFNAME ]
- mode: `config`
```config
clear ip cache [ vrf VRFNAME ]
```

### clear ip local policy
- mode: `config`
```config
clear ip local policy
```

### clear ip policy [INTERFACE]
- mode: `config`
```config
clear ip policy [INTERFACE]
IPv4
```

### clear ip route [ INTERFACE | vrf VRFNAME ]
- mode: `config-if`
```config
clear ip route [ INTERFACE | vrf VRFNAME ]
```

### clear ip traffic [INTERFACE]
- mode: `config`
```config
clear ip traffic [INTERFACE]
```

### clear ip ufs-cache
- mode: `config`
```config
clear ip ufs-cache
```

