---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ipv6_p01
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

# NEC UNIVERGE IX Interfaces & IP Addressing / IPv6 [1/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: IPv6 [1/3]

## コマンドテンプレート
### ipv6 address {ADDRESS/PREFIX-LEN
- mode: `config`
```config
ipv6 address {ADDRESS/PREFIX-LEN
```

### ipv6 autoselect enable
- mode: `config`
```config
ipv6 autoselect enable
no ipv6 autoselect enable
```

### ipv6 autoselect ra-delay [DELAY-TIME]
- mode: `config`
```config
ipv6 autoselect ra-delay [DELAY-TIME]
no ipv6 autoselect ra-delay
```

### ipv6 autoselect ra-refresh [REFRESH-TIME]
- mode: `config`
```config
ipv6 autoselect ra-refresh [REFRESH-TIME]
no ipv6 autoselect ra-refresh
```

### ipv6 cache-size SIZE
- mode: `config`
```config
ipv6 cache-size SIZE
no ipv6 cache-size [SIZE]
```

### ipv6 enable
- mode: `config`
```config
ipv6 enable
no ipv6 enable
```

### ipv6 forced-reassembly
- mode: `config`
```config
ipv6 forced-reassembly
IPv6
no ipv6 forced-reassembly
```

### ipv6 hop-limit HOP-LIMIT
- mode: `config`
```config
ipv6 hop-limit HOP-LIMIT
no ipv6 hop-limit [HOP-LIMIT]
```

### ipv6 icmp error-interval INTERVAL
- mode: `config`
```config
ipv6 icmp error-interval INTERVAL
no ipv6 icmp error-interval [INTERVAL]
```

### ipv6 interface-identifier INTERFACE-
- mode: `config`
```config
ipv6 interface-identifier INTERFACE-
IDENTIFIER
no ipv6 interface-identifier [INTERFACE-
IDENTIFIER]
```

### ipv6 local policy route-map ROUTE-MAP-NAME
- mode: `config`
```config
ipv6 local policy route-map ROUTE-MAP-NAME
no ipv6 local policy route-map [ROUTE-MAP-
NAME]
```

### ipv6 max-route MAX-ROUTE-ENTRY
- mode: `config`
```config
ipv6 max-route MAX-ROUTE-ENTRY
```

### ipv6 mtu MTU
- mode: `config`
```config
ipv6 mtu MTU
no ipv6 mtu [MTU]
```

### ipv6 multipath {per-flow | per-packet}
- mode: `config`
```config
ipv6 multipath {per-flow | per-packet}
no ipv6 multipath [per-flow | per-packet]
```

### ipv6 nd dad-attempts ATTEMPTS
- mode: `config`
```config
ipv6 nd dad-attempts ATTEMPTS
no ipv6 nd dad-attempts [ATTEMPTS]
```

### ipv6 nd garbage-time TIME
- mode: `config`
```config
ipv6 nd garbage-time TIME
no ipv6 nd garbage-time [TIME]
```

### ipv6 nd local-proxy [ACCESS-LIST]
- mode: `config`
```config
ipv6 nd local-proxy [ACCESS-LIST]
no ipv6 nd local-proxy
```

### ipv6 nd max-neighbors MAX-NEIGHBORS-
- mode: `config`
```config
ipv6 nd max-neighbors MAX-NEIGHBORS-
ENTRY
no ipv6 nd max-neighbors [MAX-NEIGHBORS-
ENTRY]
```

### ipv6 nd ns-interval INTERVAL
- mode: `config`
```config
ipv6 nd ns-interval INTERVAL
no ipv6 nd ns-interval [INTERVAL]
```

### LIST]
- mode: `config`
```config
LIST]
ipv6 nd proxy INTERFACE-NAME [ACCESS-
no ipv6 nd proxy
```

### ipv6 nd ra cur-hoplimit CUR-HOP-LIMIT
- mode: `config`
```config
ipv6 nd ra cur-hoplimit CUR-HOP-LIMIT
no ipv6 nd ra cur-hoplimit [CUR-HOP-LIMIT]
```

### ipv6 nd ra dns-server PRIMARY-ADDRESS
- mode: `config`
```config
ipv6 nd ra dns-server PRIMARY-ADDRESS
```

### ipv6 nd ra domain-name DOMAIN-NAME
- mode: `config`
```config
ipv6 nd ra domain-name DOMAIN-NAME
```

### ipv6 nd ra enable
- mode: `config`
```config
ipv6 nd ra enable
no ipv6 nd ra enable
```

### ipv6 nd ra import-prefix
- mode: `config`
```config
ipv6 nd ra import-prefix
no ipv6 nd ra import-prefix
```

