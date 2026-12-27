---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-dynamic_vpn
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: security
category: configuration
command_type: configure
openconfig_paths:
- /security
yang_modules:
- security/openconfig-security-ike.yang
- security/openconfig-security-ipsec.yang
- security/openconfig-security-types.yang
- security/openconfig-security.yang
parent_index: openconfig/security/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- security
- nec_ix
- ipsec
- ike
- ikev2
- vpn
- sa
- tunnel
- nec
- univerge
- ダイナミックvpn
- crm
- ver10
- nhrp
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / ダイナミックVPN (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 14, 制約ルール数: 0
- 章: ダイナミックVPN

## コマンドテンプレート
### nhrp disable-routing-optimization
- mode: `config`
```config
nhrp disable-routing-optimization
no nhrp disable-routing-optimization
```

### nhrp disable-traffic-indication
- mode: `config`
```config
nhrp disable-traffic-indication
no nhrp disable-traffic-indication
```

### nhrp holding-time HOLD-TIME
- mode: `config`
```config
nhrp holding-time HOLD-TIME
no nhrp holding-time
```

### nhrp local INTERFACE
- mode: `config`
```config
nhrp local INTERFACE
no nhrp local INTERFACE
```

### nhrp max-connections MAX-CONNECTIONS
- mode: `config`
```config
nhrp max-connections MAX-CONNECTIONS
no nhrp max-connections
```

### nhrp nhs PROTOCOL-
- mode: `config`
```config
nhrp nhs PROTOCOL-
ADDRESS/MASKLENGTH nbma NBMA-
ADDRESS [ipv4 | ipv6 [INTERFACE]]
no nhrp nhs
```

### nhrp register-holding-time HOLD-TIME
- mode: `config`
```config
nhrp register-holding-time HOLD-TIME
no nhrp register-holding-time
13-90
```

### nhrp shortcut-priority PRIORITY
- mode: `config`
```config
nhrp shortcut-priority PRIORITY
no nhrp shortcut-priority
```

### show dmvpn [interface INTERFACE [peer
- mode: `exec`
```config
show dmvpn [interface INTERFACE [peer
TUNNEL-ADDRESS]] [detail]
```

### show nhrp cache [interface INTERFACE] [detail]
- mode: `exec`
```config
show nhrp cache [interface INTERFACE] [detail]
13-91
```

### show nhrp interface [INTERFACE]
- mode: `exec`
```config
show nhrp interface [INTERFACE]
```

### show nhrp redirect-table
- mode: `exec`
```config
show nhrp redirect-table
```

### clear dmvpn [interface INTERFACE [peer
- mode: `config-if`
```config
clear dmvpn [interface INTERFACE [peer
TUNNEL-ADDRESS]] [[statistics] | [history]]
```

### clear nhrp redirect-table
- mode: `config`
```config
clear nhrp redirect-table
```

