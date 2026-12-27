---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-vrrp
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
- 冗長構成編
- crm
- ver10
- vrrp
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / 16. 冗長構成編 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0
- 章: 16. 冗長構成編

## コマンドテンプレート
### vrrp VR-ID authentication PASSWD
- mode: `config`
```config
vrrp VR-ID authentication PASSWD
no vrrp VR-ID authentication [PASSWD]
```

### vrrp enable
- mode: `config`
```config
vrrp enable
no vrrp enable
```

### vrrp VR-ID ip [VR-ADDR]
- mode: `config`
```config
vrrp VR-ID ip [VR-ADDR]
no vrrp VR-ID ip [VR-ADDR]
```

### vrrp [VR-ID] ip virtual-host
- mode: `config`
```config
vrrp [VR-ID] ip virtual-host
no vrrp [VR-ID] ip virtual-host
16-3
```

### vrrp VR-ID ipv6 VR-ADDR
- mode: `config`
```config
vrrp VR-ID ipv6 VR-ADDR
no vrrp VR-ID ipv6 [VR-ADDR]
```

### vrrp VR-ID preempt
- mode: `config`
```config
vrrp VR-ID preempt
no vrrp VR-ID preempt
```

### vrrp VR-ID priority PRIORITY
- mode: `config`
```config
vrrp VR-ID priority PRIORITY
no vrrp VR-ID priority [PRIORITY]
```

### vrrp VR-ID redirects
- mode: `config`
```config
vrrp VR-ID redirects
no vrrp VR-ID redirects
```

### vrrp VR-ID timers advertisement [csec]
- mode: `config`
```config
vrrp VR-ID timers advertisement [csec]
ADVERTISEMENT [delay DELAY]
vrrp VR-ID timers delay DELAY [advertisement
```

### show vrrp [VR-ID | INTERFACE-NAME | detail]
- mode: `exec`
```config
show vrrp [VR-ID | INTERFACE-NAME | detail]
```

### show vrrp [VR-ID | INTERFACE-NAME] statistics
- mode: `exec`
```config
show vrrp [VR-ID | INTERFACE-NAME] statistics
```

### clear vrrp [VR-ID | INTERFACE-NAME] statistics
- mode: `config`
```config
clear vrrp [VR-ID | INTERFACE-NAME] statistics
```

