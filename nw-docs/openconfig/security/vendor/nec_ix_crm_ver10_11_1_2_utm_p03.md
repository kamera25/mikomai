---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-utm_p03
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
- utm
- crm
- ver10
- reject
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / UTM [3/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 6, 制約ルール数: 0
- 章: UTM [3/3]

## コマンドテンプレート
### reject dry-run enable
- mode: `config`
```config
reject dry-run enable
no reject dry-run enable
```

### reject no-category
- mode: `config`
```config
reject no-category
no reject no-category
```

### reject no-response
- mode: `config`
```config
reject no-response
no reject no-response
```

### show utm web-guard ignore-url [all | group
- mode: `exec`
```config
show utm web-guard ignore-url [all | group
GROUP-ID]
```

### NAME
- mode: `config`
```config
NAME
NAME
match { ip | ipv6 } access-list ACCESS-LIST-
no match { ip | ipv6 } access-list ACCESS-LIST-
```

### description { ascii | base64 } DESC
- mode: `config`
```config
description { ascii | base64 } DESC
no description
```

