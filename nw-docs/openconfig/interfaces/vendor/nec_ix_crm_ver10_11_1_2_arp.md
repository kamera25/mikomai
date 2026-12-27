---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-arp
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
- arp
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / ARP (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0
- 章: ARP

## コマンドテンプレート
### arp auto-refresh
- mode: `config`
```config
arp auto-refresh
no arp auto-refresh
```

### arp entry IP-ADDRESS HW-ADDRESS
- mode: `config`
```config
arp entry IP-ADDRESS HW-ADDRESS
no arp entry IP-ADDRESS [HW-ADDRESS]
```

### arp limit-proxy-arp [UPPER LIMIT]
- mode: `config`
```config
arp limit-proxy-arp [UPPER LIMIT]
no arp limit-proxy-arp
```

### arp max-neighbors MAX-NEIGHBORS-ENTRY
- mode: `config`
```config
arp max-neighbors MAX-NEIGHBORS-ENTRY
no arp max-neighbors [MAX-NEIGHBORS-
ENTRY]
```

### arp timeout TIMEOUT-VALUE
- mode: `config`
```config
arp timeout TIMEOUT-VALUE
no arp timeout [TIMEOUT-VALUE]
```

### show arp entry
- mode: `exec`
```config
show arp entry
```

### show arp hardware-address
- mode: `exec`
```config
show arp hardware-address
```

### show arp neighbors
- mode: `exec`
```config
show arp neighbors
```

### show arp protocol-address
- mode: `exec`
```config
show arp protocol-address
```

### show arp statistics
- mode: `exec`
```config
show arp statistics
```

### clear arp entry
- mode: `config`
```config
clear arp entry
```

### clear arp neighbors
- mode: `config`
```config
clear arp neighbors
```

