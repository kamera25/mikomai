---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ipv6_p02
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
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / IPv6 [2/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: IPv6 [2/3]

## コマンドテンプレート
### ipv6 nd ra lifetime LIFE-TIME
- mode: `config`
```config
ipv6 nd ra lifetime LIFE-TIME
no ipv6 nd ra lifetime [LIFE-TIME]
```

### ipv6 nd ra linkmtu LINK-MTU
- mode: `config`
```config
ipv6 nd ra linkmtu LINK-MTU
no ipv6 nd ra linkmtu [LINK-MTU]
```

### ipv6 nd ra managed-config-flag
- mode: `config`
```config
ipv6 nd ra managed-config-flag
no ipv6 nd ra managed-config-flag
```

### ipv6 nd ra max-interval MAX-INTERVAL
- mode: `config`
```config
ipv6 nd ra max-interval MAX-INTERVAL
no ipv6 nd ra max-interval [MAX-INTERVAL]
```

### ipv6 nd ra min-interval MIN-INTERVAL
- mode: `config`
```config
ipv6 nd ra min-interval MIN-INTERVAL
no ipv6 nd ra min-interval [MIN-INTERVAL]
```

### ipv6 nd ra other-config-flag
- mode: `config`
```config
ipv6 nd ra other-config-flag
no ipv6 nd ra other-config-flag
```

### ipv6 nd ra prefix-advertisement PREFIX-NAME
- mode: `config`
```config
ipv6 nd ra prefix-advertisement PREFIX-NAME
```

### ipv6 nd ra reachable-time REACHABLE-TIME
- mode: `config`
```config
ipv6 nd ra reachable-time REACHABLE-TIME
no ipv6 nd ra reachable-time [REACHABLE-
TIME]
```

### ipv6 nd ra retrans-timer RETRANS-TIMER
- mode: `config`
```config
ipv6 nd ra retrans-timer RETRANS-TIMER
no ipv6 nd ra retrans-timer [RETRANS-TIMER]
```

### ipv6 nd static-neighbor ADDRESS LINKLAYER-
- mode: `config`
```config
ipv6 nd static-neighbor ADDRESS LINKLAYER-
ADDRESS
no ipv6 nd static-neighbor ADDRESS
```

### ipv6 policy route-map ROUTE-MAP-NAME
- mode: `config`
```config
ipv6 policy route-map ROUTE-MAP-NAME
no ipv6 policy route-map [ROUTE-MAP-NAME]
9-15
IPv6
```

### ipv6 prefix PREFIX-NAME PREFIX/PREFIX-LEN
- mode: `config`
```config
ipv6 prefix PREFIX-NAME PREFIX/PREFIX-LEN
```

### ipv6 qos-group PROTOCOL QOS-GROUP
- mode: `config`
```config
ipv6 qos-group PROTOCOL QOS-GROUP
no ipv6 qos-group PROTOCOL
```

### ipv6 reassembly buffers COUNT size SIZE
- mode: `config`
```config
ipv6 reassembly buffers COUNT size SIZE
```

### ipv6 redirects
- mode: `config`
```config
ipv6 redirects
no ipv6 redirects
```

### ipv6 route DESTINATION {NEXTHOP |
- mode: `config-if`
```config
ipv6 route DESTINATION {NEXTHOP |
INTERFACE [dhcp | ra]}
```

### ipv6 source-routing routing-header TYPE
- mode: `config`
```config
ipv6 source-routing routing-header TYPE
no ipv6 source-routing routing-header TYPE
```

### ipv6 tcp adjust-mss {MSS | auto}
- mode: `config`
```config
ipv6 tcp adjust-mss {MSS | auto}
no ipv6 tcp adjust-mss [MSS | auto]
```

### ipv6 traffic-class PROTOCOL dscp DSCP
- mode: `config`
```config
ipv6 traffic-class PROTOCOL dscp DSCP
no ipv6 traffic-class PROTOCOL
```

### ipv6 traffic-class tos TOS
- mode: `config`
```config
ipv6 traffic-class tos TOS
no ipv6 traffic-class tos
```

### ipv6 ufs-cache enable
- mode: `config`
```config
ipv6 ufs-cache enable
no ipv6 ufs-cache enable
```

### ipv6 ufs-cache hash SIZE
- mode: `config`
```config
ipv6 ufs-cache hash SIZE
no ipv6 ufs-cache hash SIZE
```

### ipv6 ufs-cache max-entries SIZE
- mode: `config`
```config
ipv6 ufs-cache max-entries SIZE
no ipv6 ufs-cache max-entries [SIZE]
```

### ipv6 ufs-cache timeout {tcp|udp|others} TIME
- mode: `config`
```config
ipv6 ufs-cache timeout {tcp|udp|others} TIME
no ipv6 ufs-cache timeout {tcp|udp|others} TIME
```

### ipv6 unnumbered INTERFACE
- mode: `config`
```config
ipv6 unnumbered INTERFACE
no ipv6 unnumbered [INTERFACE]
```

