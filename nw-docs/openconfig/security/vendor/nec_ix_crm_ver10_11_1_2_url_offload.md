---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-url_offload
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
- urlオフロード編
- crm
- ver10
- url-offload
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / 29. URLオフロード編 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 24, 制約ルール数: 0
- 章: 29. URLオフロード編

## コマンドテンプレート
### url-offload address-cache { positive-timeout |
- mode: `config`
```config
url-offload address-cache { positive-timeout |
negative-timeout } SEC
url-offload address-cache max-entry ENTRY
no url-offload address-cache { positive-timeout |
negative-timeout | max-entry }
```

### url-offload compatibility
- mode: `config`
```config
url-offload compatibility
no url-offload compatibility
```

### command_3
- mode: `config`
```config
url-offload excluded-target {pac [xml] | xml [pac]}
no url-offload excluded-target [pac] [xml]
```

### url-offload profile PROFILE-NAME
- mode: `config`
```config
url-offload profile PROFILE-NAME
no url-offload profile PROFILE-NAME
```

### url-offload session-cache timeout SEC
- mode: `config`
```config
url-offload session-cache timeout SEC
no url-offload session-cache timeout
```

### url-offload update [PROFILE-NAME]
- mode: `config`
```config
url-offload update [PROFILE-NAME]
```

### show url-offload address-cache [PROFILE-
- mode: `exec`
```config
show url-offload address-cache [PROFILE-
NAME]
```

### show url-offload database [profile PROFILE-
- mode: `exec`
```config
show url-offload database [profile PROFILE-
NAME] [app APPLICATION-NAME]
```

### show url-offload session-cache [PROFILE-
- mode: `exec`
```config
show url-offload session-cache [PROFILE-
NAME]
```

### show url-offload statistics [PROFILE-NAME]
- mode: `exec`
```config
show url-offload statistics [PROFILE-NAME]
```

### show url-offload status [PROFILE-NAME]
- mode: `exec`
```config
show url-offload status [PROFILE-NAME]
```

### clear url-offload address-cache [PROFILE-
- mode: `config`
```config
clear url-offload address-cache [PROFILE-
NAME]
```

### clear url-offload session-cache [PROFILE-
- mode: `config`
```config
clear url-offload session-cache [PROFILE-
NAME]
```

### clear url-offload statistics [PROFILE-NAME]
- mode: `config`
```config
clear url-offload statistics [PROFILE-NAME]
```

### list URLLIST
- mode: `config`
```config
list URLLIST
no list URLLIST
```

### offload-protocol PROTOCOL
- mode: `config`
```config
offload-protocol PROTOCOL
no offload-protocol
```

### offload-scheme { permit | deny }
- mode: `config`
```config
offload-scheme { permit | deny }
```

### proxy-config { pac-file PAC-URL | server PROXY-
- mode: `config`
```config
proxy-config { pac-file PAC-URL | server PROXY-
ADDRESS }
no proxy-config { pac-file | server }
```

### source-interface INTERFACE
- mode: `config-if`
```config
source-interface INTERFACE
no source-interface
```

### ssl-protocol SSL-PROTOCOL
- mode: `config`
```config
ssl-protocol SSL-PROTOCOL
no ssl-protocol
```

### transport { ip | ipv6 }
- mode: `config`
```config
transport { ip | ipv6 }
no transport
```

### update-interval HOUR
- mode: `config`
```config
update-interval HOUR
no update-interval
```

### url { URL | netmeister }
- mode: `config`
```config
url { URL | netmeister }
no url
```

### ip url-offload profile PROFILE-NAME [unmatch-
- mode: `config`
```config
ip url-offload profile PROFILE-NAME [unmatch-
action discard [no-negative-cache]] [match-
action ignore-filter]
no ip url-offload profile
```

