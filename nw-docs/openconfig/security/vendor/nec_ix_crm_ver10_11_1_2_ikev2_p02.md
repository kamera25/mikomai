---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-ikev2_p02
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
- crm
- ver10
- source-address
- suppress
- initial-contact
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / IKEv2 [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 21, 制約ルール数: 0
- 章: IKEv2 [2/2]

## コマンドテンプレート
### source-address { [SOURCE-ADDRESS]
- mode: `config`
```config
source-address { [SOURCE-ADDRESS]
```

### suppress { send-delete | send-rekey }
- mode: `config`
```config
suppress { send-delete | send-rekey }
no suppress { send-delete | send-rekey }
ikev2 suppress { send-delete | send-rekey }
no ikev2 suppress { send-delete | send-rekey }
```

### ikev2 authentication { eap-md5 | psk } id { fqdn
- mode: `config`
```config
ikev2 authentication { eap-md5 | psk } id { fqdn
FQDN | keyid KEYID | ipv4 ADDRESS | ipv6
ADDRESS | rfc822-addr MAILADDR} key
{ char | hex | secret } SHARED-KEY
no ikev2 authentication { eap-md5 | psk } id
{ fqdn FQDN | keyid KEYID | ipv4 ADDRESS |
```

### initial-contact [ disable ]
- mode: `config`
```config
initial-contact [ disable ]
no initial-contact
ikev2 initial-contact [ disable ]
no ikev2 initial-contact
```

### ikev2 binding PROFILE-NAME
- mode: `config`
```config
ikev2 binding PROFILE-NAME
no ikev2 binding
```

### ikev2 connect-type { auto | trigger }
- mode: `config`
```config
ikev2 connect-type { auto | trigger }
no ikev2 connect-type
```

### ikev2 default-profile
- mode: `config`
```config
ikev2 default-profile
no ikev2 default-profile
```

### ikev2 ipsec mtu ignore
- mode: `config`
```config
ikev2 ipsec mtu ignore
no ikev2 ipsec mtu ignore
```

### ikev2 ipsec pre-fragment
- mode: `config`
```config
ikev2 ipsec pre-fragment
no ikev2 ipsec pre-fragment
```

### ikev2 peer PEER-ADDRESS [authentication
- mode: `config`
```config
ikev2 peer PEER-ADDRESS [authentication
```

### ikev2 peer-fqdn-ipv4 DOMAIN-NAME
- mode: `config`
```config
ikev2 peer-fqdn-ipv4 DOMAIN-NAME
```

### ikev2 peer-fqdn-ipv6 DOMAIN-NAME
- mode: `config`
```config
ikev2 peer-fqdn-ipv6 DOMAIN-NAME
```

### ikev2 peer-ngn-dynamic authentication psk id
- mode: `config`
```config
ikev2 peer-ngn-dynamic authentication psk id
{fqdn FQDN | keyid KEYID | ipv4 ADDRESS |
ipv6 ADDRESS | rfc822-addr MAILADDR}
ikev2 peer-ngn-dynamic authentication radius
no ikev2 peer-ngn-dynamic
```

### ikev2 profile PROFILE-NAME
- mode: `config`
```config
ikev2 profile PROFILE-NAME
no ikev2 profile PROFILE-NAME
```

### show ikev2 child-sa [peer-id { fqdn FQDN | keyid
- mode: `exec`
```config
show ikev2 child-sa [peer-id { fqdn FQDN | keyid
KEYID | ipv4 ADDRESS | ipv6 ADDRESS |
rfc822-addr MAILADDR }]
show ikev2 child-sa [brief]
```

### show ikev2 sa [peer-id { fqdn FQDN | keyid
- mode: `exec`
```config
show ikev2 sa [peer-id { fqdn FQDN | keyid
KEYID | ipv4 ADDRESS | ipv6 ADDRESS |
rfc822-addr MAILADDR }]
show ikev2 sa [brief]
```

### command_42
- mode: `exec`
```config
show ikev2 statistics [peer-id { fqdn FQDN | keyid
KEYID | ipv4 ADDRESS | ipv6 ADDRESS |
rfc822-addr MAILADDR }]
```

### command_43
- mode: `config`
```config
clear ikev2 child-sa [peer-id { fqdn FQDN | keyid
KEYID | ipv4 ADDRESS | ipv6 ADDRESS |
rfc822-addr MAILADDR }]
13-71
```

### clear ikev2 history [peer-id { fqdn FQDN | keyid
- mode: `config`
```config
clear ikev2 history [peer-id { fqdn FQDN | keyid
KEYID | ipv4 ADDRESS | ipv6 ADDRESS |
rfc822-addr MAILADDR }]
```

### clear ikev2 sa [peer-id { fqdn FQDN | keyid
- mode: `config`
```config
clear ikev2 sa [peer-id { fqdn FQDN | keyid
KEYID | ipv4 ADDRESS | ipv6 ADDRESS |
rfc822-addr MAILADDR }]
```

### clear ikev2 statistics
- mode: `config`
```config
clear ikev2 statistics
```

