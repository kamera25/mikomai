---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-pki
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
- pki
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / PKI (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 13, 制約ルール数: 0
- 章: PKI

## コマンドテンプレート
### pki cert export bundle url URL
- mode: `config`
```config
pki cert export bundle url URL
```

### pki cert export pem name NAME
- mode: `config`
```config
pki cert export pem name NAME
```

### pki cert import bundle url URL [account
- mode: `config`
```config
pki cert import bundle url URL [account
ACCOUNT] [password PASSWORD] [ipv6]
```

### pki cert import der name NAME url URL [account
- mode: `config`
```config
pki cert import der name NAME url URL [account
ACCOUNT] [password PASSWORD] [ipv6]
```

### pki cert import pem name NAME [url URL
- mode: `config`
```config
pki cert import pem name NAME [url URL
```

### pki cert rename CURRENT-NAME NEW-NAME
- mode: `config`
```config
pki cert rename CURRENT-NAME NEW-NAME
```

### pki pkcs12 import [crypto CRYPTO] name NAME
- mode: `config`
```config
pki pkcs12 import [crypto CRYPTO] name NAME
url URL [account ACCOUNT] [password
PASSWORD] [ipv6] [ssl-protocol SSL-
PROTOCOL]
```

### pki private-key export { bundle | pem { rsa |
- mode: `config`
```config
pki private-key export { bundle | pem { rsa |
dsa } } crypto CRYPTO [file FILE]
```

### pki private-key generate { rsa | dsa }
- mode: `config`
```config
pki private-key generate { rsa | dsa }
```

### pki private-key import { bundle | pem { rsa |
- mode: `config`
```config
pki private-key import { bundle | pem { rsa |
dsa } } crypto CRYPTO [file FILE]
```

### show pki cert [name NAME] [brief | detail]
- mode: `exec`
```config
show pki cert [name NAME] [brief | detail]
```

### pki cert erase { name NAME | bundle }
- mode: `config`
```config
pki cert erase { name NAME | bundle }
```

### pki private-key erase { rsa | dsa }
- mode: `config`
```config
pki private-key erase { rsa | dsa }
```

