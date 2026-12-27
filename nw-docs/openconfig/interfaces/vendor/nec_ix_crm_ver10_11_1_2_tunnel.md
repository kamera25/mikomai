---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-tunnel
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
- トンネル
- crm
- ver10
- tunnel
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / トンネル (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 16, 制約ルール数: 0
- 章: トンネル

## コマンドテンプレート
### tunnel adjust-mtu {auto | MTU}
- mode: `config`
```config
tunnel adjust-mtu {auto | MTU}
no tunnel adjust-mtu [auto | MTU]
```

### tunnel checksum
- mode: `config`
```config
tunnel checksum
no tunnel checksum
```

### tunnel destination {DESTINATION_ADDRESS |
- mode: `config`
```config
tunnel destination {DESTINATION_ADDRESS |
fqdn FQDN}
no tunnel destination
```

### tunnel df-bit DF-BIT
- mode: `config`
```config
tunnel df-bit DF-BIT
no tunnel df-bit [DF-BIT]
```

### tunnel keepalive [period INTERVAL] [retries
- mode: `config`
```config
tunnel keepalive [period INTERVAL] [retries
DEAD-PEER-DETECTS] [recoveries REVIVE-
PEER-DETECTS]
no tunnel keepalive
```

### tunnel key KEY
- mode: `config`
```config
tunnel key KEY
no tunnel key
```

### tunnel mode TUNNEL_MODE
- mode: `config`
```config
tunnel mode TUNNEL_MODE
```

### tunnel outgoing-interface { INTERFACE }
- mode: `config-if`
```config
tunnel outgoing-interface { INTERFACE }
```

### tunnel sequence-number
- mode: `config`
```config
tunnel sequence-number
no tunnel sequence-number
```

### tunnel source {SOURCE_ADDRESS |
- mode: `config`
```config
tunnel source {SOURCE_ADDRESS |
INTERFACE}
no tunnel source
```

### tunnel v6pv url URL
- mode: `config`
```config
tunnel v6pv url URL
no tunnel v6pv url [URL]
```

### tunnel v6pv user l USERNAME { password |
- mode: `config`
```config
tunnel v6pv user l USERNAME { password |
12-6
secret-password } PASSWORD
no tunnel v6pv user
```

### tunnel vsid VSID
- mode: `config`
```config
tunnel vsid VSID
no tunnel vsid
```

### show tunnel status
- mode: `exec`
```config
show tunnel status
```

### clear tunnel statistics
- mode: `config`
```config
clear tunnel statistics
```

### clear tunnel status
- mode: `config`
```config
clear tunnel status
```

