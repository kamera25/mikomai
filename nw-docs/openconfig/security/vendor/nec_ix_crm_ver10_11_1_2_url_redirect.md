---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-url_redirect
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
- urlリダイレクト編
- crm
- ver10
- http-redirect
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / 28. URLリダイレクト編 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 9, 制約ルール数: 0
- 章: 28. URLリダイレクト編

## コマンドテンプレート
### http-redirect enable
- mode: `config`
```config
http-redirect enable
no http-redirect enable
```

### http-redirect exclude {ip | ipv6 | mac}
- mode: `config`
```config
http-redirect exclude {ip | ipv6 | mac}
ACCESS-LIST-NAME
no http-redirect exclude {ip | ipv6 | mac}
```

### http-redirect idle SECOND
- mode: `config`
```config
http-redirect idle SECOND
no http-redirect idle
```

### http-redirect ignore captive-portal-detection
- mode: `config`
```config
http-redirect ignore captive-portal-detection
no http-redirect ignore captive-portal-detection
```

### http-redirect interval
- mode: `config`
```config
http-redirect interval
{day DAY | hour HOUR | minute MINUTE}
no http-redirect interval
```

### http-redirect non-browser-interval
- mode: `config`
```config
http-redirect non-browser-interval
{day DAY | hour HOUR | minute MINUTE}
no http-redirect non-browser-interval
```

### http-redirect mode web-auth
- mode: `config`
```config
http-redirect mode web-auth
no http-redirect mode web-auth
```

### http-redirect url URL
- mode: `config`
```config
http-redirect url URL
no http-redirect url
```

### show http-redirect information
- mode: `exec`
```config
show http-redirect information
```

