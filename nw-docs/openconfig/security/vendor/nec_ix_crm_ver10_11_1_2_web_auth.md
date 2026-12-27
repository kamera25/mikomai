---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-web_auth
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
- web認証
- crm
- ver10
- web-auth
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / Web認証 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 11, 制約ルール数: 0
- 章: Web認証

## コマンドテンプレート
### web-auth enable
- mode: `config`
```config
web-auth enable
no web-auth enable
```

### web-auth ignore-address MAC-ADDRESS
- mode: `config`
```config
web-auth ignore-address MAC-ADDRESS
no web-auth ignore-address MAC-ADDRESS
```

### web-auth ignore-protocol PROTOCOL
- mode: `config`
```config
web-auth ignore-protocol PROTOCOL
no web-auth ignore-protocol PROTOCOL
```

### web-auth max-entry NUM
- mode: `config`
```config
web-auth max-entry NUM
no web-auth max-entry
```

### web-auth timeout offline-detection MIN
- mode: `config`
```config
web-auth timeout offline-detection MIN
no web-auth timeout offline-detection
```

### web-auth timeout reauth-period MIN
- mode: `config`
```config
web-auth timeout reauth-period MIN
no web-auth timeout reauth-period
```

### web-auth username USERNAME { password |
- mode: `config`
```config
web-auth username USERNAME { password |
secret-password } PASSWORD
no web-auth username USERNAME
```

### show web-auth statistics
- mode: `exec`
```config
show web-auth statistics
5-23
```

### show web-auth terminal [MAC-ADDRESS]
- mode: `exec`
```config
show web-auth terminal [MAC-ADDRESS]
```

### clear web-auth statistics [MAC-ADDRESS]
- mode: `config`
```config
clear web-auth statistics [MAC-ADDRESS]
```

### clear web-auth terminal { MAC-ADDRESS |
- mode: `config`
```config
clear web-auth terminal { MAC-ADDRESS |
unauthenticated | all }
```

