---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-crtp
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
- crtp
- crm
- ver10
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / CRTP (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0
- 章: CRTP

## コマンドテンプレート
### ip rtp compression-connections CONNECTION-
- mode: `config`
```config
ip rtp compression-connections CONNECTION-
NUMBER
no ip rtp compression-connections
```

### ip rtp compression-mode
- mode: `config`
```config
ip rtp compression-mode
{de-facto-standard | proprietary}
no ip rtp compression-mode
{de-facto-standard | proprietary}
```

### ip rtp header-compression
- mode: `config`
```config
ip rtp header-compression
no ip rtp header-compression
```

### ip rtp port LOWEST-UDP-PORT RANGE-OF-
- mode: `config`
```config
ip rtp port LOWEST-UDP-PORT RANGE-OF-
PORTS
no ip rtp port [LOWEST-UDP-PORT] [RANGE-
OF-PORTS]
```

### ip rtp tcp-compression-connections
- mode: `config`
```config
ip rtp tcp-compression-connections
CONNECTION-NUMBER
no ip rtp tcp-compression-connections
```

### NAME]
- mode: `config`
```config
NAME]
show ip rtp header-compression [INTERFACE-
```

### show ip rtp tcp-header-compression
- mode: `exec`
```config
show ip rtp tcp-header-compression
```

### clear ip rtp tcp-header-compression
- mode: `config`
```config
clear ip rtp tcp-header-compression
```

