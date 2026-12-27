---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-utm_p01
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
- filter]]
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / UTM [1/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: UTM [1/3]

## コマンドテンプレート
### utm anti-virus [group GROUP-ID]
- mode: `config`
```config
utm anti-virus [group GROUP-ID]
no utm anti-virus [group GROUP-ID]
```

### filter]]
- mode: `config`
```config
filter]]
utm enable [[ips] [anti-virus] [web-guard] [url-
UTM
no utm enable
```

### utm group GROUP-ID
- mode: `config`
```config
utm group GROUP-ID
no utm group GROUP-ID
```

### utm https-port PORT
- mode: `config`
```config
utm https-port PORT
no utm https-port PORT
```

### command_5
- mode: `config`
```config
utm ignore [ anti-virus | ips | url-filter | web-
guard ] { ip | ipv6 } access-list ACCESS-LIST-
NAME
no utm ignore [ anti-virus | ips | url-filter | web-
guard ] { ip | ipv6 } access-list
```

### utm interface INTERFACE
- mode: `config-if`
```config
utm interface INTERFACE
no utm interface INTERFACE
```

### utm ips [group GROUP-ID]
- mode: `config`
```config
utm ips [group GROUP-ID]
no utm ips [group GROUP-ID]
```

### utm led alert-time TIME
- mode: `config`
```config
utm led alert-time TIME
no utm led alert-time
```

### failed]]
- mode: `config`
```config
failed]]
utm led enable [none | [alert] [license] [startup-
13-99
no utm led enable
```

### utm license days-before-alert DAYS
- mode: `config`
```config
utm license days-before-alert DAYS
no utm license days-before-alert
```

### utm license key { LICENSE-KEY | netmeister }
- mode: `config`
```config
utm license key { LICENSE-KEY | netmeister }
no utm license key
```

### utm license update UPDATE-KEY
- mode: `config`
```config
utm license update UPDATE-KEY
```

### utm license validate-immediately
- mode: `config`
```config
utm license validate-immediately
```

### utm max-session SESSIONS
- mode: `config`
```config
utm max-session SESSIONS
no utm max-session
```

### utm outgoing-interface INTERFACE [IPv4-
- mode: `config-if`
```config
utm outgoing-interface INTERFACE [IPv4-
NEXTHOP | auto]
no utm outgoing-interface
```

### utm out-of-service-action drop
- mode: `config`
```config
utm out-of-service-action drop
no utm out-of-service-action
```

### utm proxy PROXY-ADDRESS
- mode: `config`
```config
utm proxy PROXY-ADDRESS
no utm proxy
```

### utm query url-category URL
- mode: `config`
```config
utm query url-category URL
```

### utm redirect URL
- mode: `config`
```config
utm redirect URL
no utm redirect
```

### command_20
- mode: `config`
```config
utm security-log [disable | [ips] [anti-virus] [web-
guard] [url-filter]]
no utm security-log
```

### utm security-log-analytics enable
- mode: `config`
```config
utm security-log-analytics enable
no utm security-log-analytics enable
```

### utm security-report disable
- mode: `config`
```config
utm security-report disable
no utm security-report disable
```

### utm server-profile-update URL
- mode: `config`
```config
utm server-profile-update URL
```

### utm signature update-immediately
- mode: `config`
```config
utm signature update-immediately
```

### utm signature update-time UPDATE-TIME
- mode: `config`
```config
utm signature update-time UPDATE-TIME
```

