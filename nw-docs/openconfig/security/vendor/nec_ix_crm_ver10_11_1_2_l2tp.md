---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-l2tp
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
- l2tp
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / L2TP (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0
- 章: L2TP

## コマンドテンプレート
### l2tp hello-interval INTERVAL
- mode: `config`
```config
l2tp hello-interval INTERVAL
no l2tp hello-interval
```

### l2tp history max-records MAX-RECORDS
- mode: `config`
```config
l2tp history max-records MAX-RECORDS
no l2tp history max-records
```

### l2tp password { plain | secret } PASSWORD
- mode: `config`
```config
l2tp password { plain | secret } PASSWORD
no l2tp password
```

### l2tp retransmit count COUNT
- mode: `config`
```config
l2tp retransmit count COUNT
```

### l2tp session idle-time IDLE-TIME
- mode: `config`
```config
l2tp session idle-time IDLE-TIME
no l2tp session idle-time
```

### show l2tp active
- mode: `exec`
```config
show l2tp active
```

### show l2tp history [latest]
- mode: `exec`
```config
show l2tp history [latest]
```

### show l2tp statistics
- mode: `exec`
```config
show l2tp statistics
```

### clear l2tp history
- mode: `config`
```config
clear l2tp history
```

### clear l2tp statistics
- mode: `config`
```config
clear l2tp statistics
```

