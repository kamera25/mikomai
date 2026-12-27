---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-ipsec_p01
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

# NEC UNIVERGE IX Security (IKE / IPsec) / IPsec [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: IPsec [1/2]

## コマンドテンプレート
### ipsec anti-replay [MAP-NAME]
- mode: `config`
```config
ipsec anti-replay [MAP-NAME]
no ipsec anti-replay [MAP-NAME]
```

### ipsec autokey-map
- mode: `config`
```config
ipsec autokey-map
MAP-NAME
ACCESS-LIST-NAME
{peer PEER-ADDRESS
| peer-fqdn-ipv4 DOMAIN-NAME
| peer-fqdn-ipv6 DOMAIN-NAME} [pfs
```

### ipsec autokey-proposal PROPOSAL
- mode: `config`
```config
ipsec autokey-proposal PROPOSAL
```

### ipsec commit-bit [MAP-NAME [quick-mode]]
- mode: `config`
```config
ipsec commit-bit [MAP-NAME [quick-mode]]
no ipsec commit-bit [MAP-NAME]
```

### ipsec delete-notify [PACKETS SECONDS]
- mode: `config`
```config
ipsec delete-notify [PACKETS SECONDS]
no ipsec delete-notify
```

### ipsec dynamic-map
- mode: `config`
```config
ipsec dynamic-map
MAP-NAME
ACCESS-LIST-NAME
```

### ipsec ike-passthru
- mode: `config`
```config
ipsec ike-passthru
no ipsec ike-passthru
```

### ipsec interoperability deny-pfs-missmatch
- mode: `config`
```config
ipsec interoperability deny-pfs-missmatch
no ipsec interoperability deny-pfs-missmatch
```

### ipsec local-id MAP-NAME LOCAL-ID
- mode: `config`
```config
ipsec local-id MAP-NAME LOCAL-ID
no ipsec local-id [MAP-NAME]
```

### ipsec manualkey
- mode: `config`
```config
ipsec manualkey
MANUALKEY-NAME
```

### ipsec manualkey-map MAP-NAME
- mode: `config`
```config
ipsec manualkey-map MAP-NAME
ACCESS-LIST-NAME
peer PEER-ADDRESS
INBOUND-MANUALKEY-NAME
/ESP-SPI/AH-SPI
OUTBOUND-MANUALKEY-NAME
```

### ipsec policy MODE
- mode: `config`
```config
ipsec policy MODE
MAP-NAME [DIRECTION] [df-bit DF-BIT]
```

### ipsec poller queue-length LOW-LENGTH
- mode: `config`
```config
ipsec poller queue-length LOW-LENGTH
```

### ipsec rekey remaining-lifetime default second
- mode: `config`
```config
ipsec rekey remaining-lifetime default second
SECONDS
no ipsec rekey remaining-lifetime default [second
SECONDS]
```

### ipsec rekey remaining-lifetime policy MAP-NAME
- mode: `config`
```config
ipsec rekey remaining-lifetime policy MAP-NAME
second SECONDS
no ipsec rekey remaining-lifetime policy MAP-
NAME [second SECONDS]
```

### ipsec rekey unconditional-rekeying [policy MAP-
- mode: `config`
```config
ipsec rekey unconditional-rekeying [policy MAP-
NAME]
no ipsec rekey unconditional-rekeying [policy
MAP-NAME]
```

### ipsec remote-id
- mode: `config`
```config
ipsec remote-id
MAP-NAME
REMOTE-ID
no ipsec remote-id [MAP-NAME]
```

### ipsec sa-autorefresh
- mode: `config`
```config
ipsec sa-autorefresh
no ipsec sa-autorefresh
```

### ipsec source-address [MAP-NAME]
- mode: `config`
```config
ipsec source-address [MAP-NAME]
{SOURCE-ADDRESS | INTERFACE-NAME}
no ipsec source-address [MAP-NAME]
```

### show ipsec autokey-map [MAP-NAME]
- mode: `exec`
```config
show ipsec autokey-map [MAP-NAME]
```

### show ipsec autokey-proposal [PROPOSAL]
- mode: `exec`
```config
show ipsec autokey-proposal [PROPOSAL]
```

### show ipsec delete-notify
- mode: `exec`
```config
show ipsec delete-notify
IPsec
```

### show ipsec dynamic-map [MAP-NAME]
- mode: `exec`
```config
show ipsec dynamic-map [MAP-NAME]
```

### show ipsec identity
- mode: `exec`
```config
show ipsec identity
```

### show ipsec manualkey [MANUALKEY-NAME]
- mode: `exec`
```config
show ipsec manualkey [MANUALKEY-NAME]
```

