---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-utm_p02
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
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / UTM [2/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: UTM [2/3]

## コマンドテンプレート
### utm source-address { SOURCE-ADDRESS |
- mode: `config-if`
```config
utm source-address { SOURCE-ADDRESS |
INTERFACE }
no utm source-address
```

### utm time-synchronization
- mode: `config`
```config
utm time-synchronization
no utm time-synchronization
```

### utm url-filter [group GROUP-ID]
- mode: `config`
```config
utm url-filter [group GROUP-ID]
no utm url-filter [group GROUP-ID]
```

### utm web-guard [group GROUP-ID]
- mode: `config`
```config
utm web-guard [group GROUP-ID]
no utm web-guard [group GROUP-ID]
UTM
```

### show utm license
- mode: `exec`
```config
show utm license
```

### show utm security-report [FUNC] [PERIOD]
- mode: `exec`
```config
show utm security-report [FUNC] [PERIOD]
```

### show utm statistics
- mode: `exec`
```config
show utm statistics
```

### show utm status [all | group GROUP-ID]
- mode: `exec`
```config
show utm status [all | group GROUP-ID]
```

### command_34
- mode: `config`
```config
clear utm led { alert | license | startup-failed }
```

### clear utm statistics
- mode: `config`
```config
clear utm statistics
```

### clear utm url-filter cache
- mode: `config`
```config
clear utm url-filter cache
```

### action ACTION
- mode: `config`
```config
action ACTION
no action
```

### ignore id VID
- mode: `config`
```config
ignore id VID
no ignore id VID
```

### command_39
- mode: `config`
```config
protocol [disable | [http] [ftp] [pop3] [smtp] [imap]]
no protocol
```

### scan-size FILE-SIZE
- mode: `config`
```config
scan-size FILE-SIZE
no scan-size
13-109
```

### scan decomp-bomb
- mode: `config`
```config
scan decomp-bomb
no scan decomp-bomb
```

### scan compress-file
- mode: `config`
```config
scan compress-file
no scan compress-file
```

### show utm anti-virus ignore-id [all | group
- mode: `exec`
```config
show utm anti-virus ignore-id [all | group
GROUP-ID]
```

### basic-inspection ACTION
- mode: `config`
```config
basic-inspection ACTION
no basic-inspection
```

### extended-inspection protocol-anomaly ACTION
- mode: `config`
```config
extended-inspection protocol-anomaly ACTION
no extended-inspection protocol-anomaly
```

### extended-inspection traffic-anomaly [ ACTION |
- mode: `config`
```config
extended-inspection traffic-anomaly [ ACTION |
block-period TIME ]
no extended-inspection traffic-anomaly
```

### ignore id SID
- mode: `config`
```config
ignore id SID
no ignore id SID
```

### show utm ips ignore-id [all | group GROUP-ID]
- mode: `exec`
```config
show utm ips ignore-id [all | group GROUP-ID]
```

### ignore url URL
- mode: `config`
```config
ignore url URL
no ignore url URL
```

### reject category [CATEGORY]
- mode: `config`
```config
reject category [CATEGORY]
no reject category
```

