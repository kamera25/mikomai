---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-ike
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
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / IKE (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 24, 制約ルール数: 0
- 章: IKE

## コマンドテンプレート
### ike commit-bit [IKE-POLICY]
- mode: `config`
```config
ike commit-bit [IKE-POLICY]
no ike commit-bit [IKE-POLICY]
```

### ike initial-contact { always | payload }
- mode: `config`
```config
ike initial-contact { always | payload }
no ike initial-contact { always | payload }
```

### ike interoperability unprotected-aggressive-mode
- mode: `config`
```config
ike interoperability unprotected-aggressive-mode
policy IKE-POLICY
no ike interoperability unprotected-aggressive-
mode policy IKE-POLICY
```

### ike keepalive
- mode: `config`
```config
ike keepalive
IKE-POLICY
```

### ike local-id
- mode: `config`
```config
ike local-id
IKE-POLICY
{ keyid KEYID | address ADDRESS | fqdn
FQDN | user-fqdn USER-FQDN }
no ike local-id [IKE-POLICY]
```

### ike nat-traversal [policy POLICY] [keepalive
- mode: `config`
```config
ike nat-traversal [policy POLICY] [keepalive
SECOND] [force]
no ike nat-traversal [policy POLICY]
13-41
```

### ike policy IKE-POLICY
- mode: `config`
```config
ike policy IKE-POLICY
{ peer { PEER-ADDRESS | any | ngn-
dynamic }
| peer-fqdn-ipv4 DOMAIN-NAME
| peer-fqdn-ipv6 DOMAIN-NAME }
key PRE-SHARED-KEY
```

### ike proposal IKE-PROPOSAL
- mode: `config`
```config
ike proposal IKE-PROPOSAL
```

### ike rekey remaining-lifetime default second
- mode: `config`
```config
ike rekey remaining-lifetime default second
SECONDS
no ike rekey remaining-lifetime default [second
SECONDS]
```

### ike rekey remaining-lifetime policy IKE-POLICY
- mode: `config`
```config
ike rekey remaining-lifetime policy IKE-POLICY
second SECONDS
no ike rekey remaining-lifetime policy IKE-
POLICY [second SECONDS]
```

### ike remote-id
- mode: `config`
```config
ike remote-id
IKE-POLICY
{ keyid KEYID | address ADDRESS
|fqdn FQDN | user-fqdn USER-FQDN }
no ike remote-id [IKE-POLICY]
```

### ike retransmit-count [RETRIES]
- mode: `config`
```config
ike retransmit-count [RETRIES]
no ike retransmit-count
```

### ike retransmit-interval [SECONDS]
- mode: `config`
```config
ike retransmit-interval [SECONDS]
no ike retransmit-interval
```

### ike send-delete
- mode: `config`
```config
ike send-delete
13-45
no ike send-delete
```

### ike suppress-dangling [IKE-POLICY]
- mode: `config`
```config
ike suppress-dangling [IKE-POLICY]
no ike suppress-dangling [IKE-POLICY]
```

### show ike identity
- mode: `exec`
```config
show ike identity
```

### show ike keepalive
- mode: `exec`
```config
show ike keepalive
```

### show ike policy [IKE-POLICY]
- mode: `exec`
```config
show ike policy [IKE-POLICY]
```

### show ike proposal [IKE-PROPOSAL]
- mode: `exec`
```config
show ike proposal [IKE-PROPOSAL]
```

### show ike sa [policy IKE-POLICY | brief]
- mode: `exec`
```config
show ike sa [policy IKE-POLICY | brief]
```

### show ike statistics
- mode: `exec`
```config
show ike statistics
```

### clear ike dead-timer
- mode: `config`
```config
clear ike dead-timer
```

### clear ike sa [IKE-POLICY]
- mode: `config`
```config
clear ike sa [IKE-POLICY]
```

### clear ike statistics
- mode: `config`
```config
clear ike statistics
13-48
IKE
```

