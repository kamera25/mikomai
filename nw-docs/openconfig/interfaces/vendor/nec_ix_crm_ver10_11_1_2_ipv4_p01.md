---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ipv4_p01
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
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / IPv4 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: IPv4 [1/2]

## コマンドテンプレート
### ip address {ADDRESS/MASKLENGTH
- mode: `config`
```config
ip address {ADDRESS/MASKLENGTH
```

### ip cache-size [ vrf VRFNAME ] SIZE
- mode: `config`
```config
ip cache-size [ vrf VRFNAME ] SIZE
no ip cache-size [ vrf VRFNAME ] [ SIZE ]
```

### ip directed-broadcast
- mode: `config`
```config
ip directed-broadcast
no ip directed-broadcast
```

### ip forced-fragment
- mode: `config`
```config
ip forced-fragment
no ip forced-fragment
```

### ip icmp error-interval INTERVAL
- mode: `config`
```config
ip icmp error-interval INTERVAL
no ip icmp error-interval [INTERVAL]
```

### ip local policy route-map ROUTE-MAP-NAME
- mode: `config`
```config
ip local policy route-map ROUTE-MAP-NAME
no ip local policy route-map [ROUTE-MAP-
NAME]
```

### ip local-proxy-arp [ACCESS-LIST]
- mode: `config`
```config
ip local-proxy-arp [ACCESS-LIST]
no ip local-proxy-arp
```

### ip max-route SIZE
- mode: `config`
```config
ip max-route SIZE
no ip max-route [SIZE]
```

### ip mtu MTU
- mode: `config`
```config
ip mtu MTU
no ip mtu [MTU]
```

### packet}
- mode: `config-if`
```config
packet}
ip multipath {per-flow | per-flow-fix-interface |per-
no ip multipath
```

### ip policy route-map ROUTE-MAP-NAME
- mode: `config`
```config
ip policy route-map ROUTE-MAP-NAME
no ip policy route-map [ROUTE-MAP-NAME]
```

### ip proxy-arp [ACCESS-LIST]
- mode: `config`
```config
ip proxy-arp [ACCESS-LIST]
no ip proxy-arp
```

### ip qos-group PROTOCOL QOS-GROUP
- mode: `config`
```config
ip qos-group PROTOCOL QOS-GROUP
no ip qos-group PROTOCOL
```

### ip reassembly buffers
- mode: `config`
```config
ip reassembly buffers
COUNT size SIZE [holdtime HOLDTIME]
no ip reassembly
```

### ip redirects
- mode: `config`
```config
ip redirects
no ip redirects
```

### ip route [ vrf VRFNAME ]
- mode: `config-if`
```config
ip route [ vrf VRFNAME ]
{ADDRESS/MASKLENGTH | default}
{NEXTHOP [INTERFACE]
| INTERFACE [NEXTHOP | dhcp]} [connected]
```

### ip source-routing
- mode: `config`
```config
ip source-routing
no ip source-routing
```

### ip tcp adjust-mss {MSS | auto}
- mode: `config`
```config
ip tcp adjust-mss {MSS | auto}
no ip tcp adjust-mss [MSS | auto]
```

### ip type-of-service PROTOCOL
- mode: `config`
```config
ip type-of-service PROTOCOL
{precedence PRECEDENCE [tos TOS]
| tos TOS [precedence PRECEDENCE]
| dscp DSCP}
no ip type-of-service PROTOCOL
```

### ip ufs-cache enable
- mode: `config`
```config
ip ufs-cache enable
no ip ufs-cache enable
IPv4
```

### ip ufs-cache hash SIZE
- mode: `config`
```config
ip ufs-cache hash SIZE
no ip ufs-cache hash SIZE
```

### ip ufs-cache max-entries SIZE
- mode: `config`
```config
ip ufs-cache max-entries SIZE
no ip ufs-cache max-entries [SIZE]
```

### ip ufs-cache timeout {tcp | udp | others} TIME
- mode: `config`
```config
ip ufs-cache timeout {tcp | udp | others} TIME
no ip ufs-cache timeout {tcp | udp | others} TIME
```

### ip unnumbered [INTERFACE]
- mode: `config`
```config
ip unnumbered [INTERFACE]
no ip unnumbered [INTERFACE]
```

### ip vrf forwarding VRFNAME
- mode: `config`
```config
ip vrf forwarding VRFNAME
no ip vrf forwarding
```

