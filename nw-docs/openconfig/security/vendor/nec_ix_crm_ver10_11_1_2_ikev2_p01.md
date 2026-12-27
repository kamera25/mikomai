---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-ikev2_p01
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
- anti-replay
- cert
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / IKEv2 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: IKEv2 [1/2]

## コマンドテンプレート
### anti-replay [off]
- mode: `config`
```config
anti-replay [off]
no anti-replay
ikev2 anti-replay [off]
no ikev2 anti-replay
```

### cert cacert name NAME
- mode: `config`
```config
cert cacert name NAME
no cert cacert
ikev2 cert cacert name NAME
no ikev2 cert cacert
IKEv2
```

### cert ignore signature [off]
- mode: `config`
```config
cert ignore signature [off]
no cert ignore signature
ikev2 cert ignore signature [off]
no ikev2 cert ignore signature
```

### cert ignore subject-alt-name [off]
- mode: `config`
```config
cert ignore subject-alt-name [off]
no cert ignore subject-alt-name
ikev2 cert ignore subject-alt-name [off]
no ikev2 cert ignore subject-alt-name
```

### cert ignore validity [off]
- mode: `config`
```config
cert ignore validity [off]
no cert ignore validity
ikev2 cert ignore validity [off]
no ikev2 cert ignore validity
```

### cert mycert name NAME
- mode: `config`
```config
cert mycert name NAME
no cert mycert
ikev2 cert mycert name NAME
no ikev2 cert mycert
```

### child-lifetime SECONDS
- mode: `config`
```config
child-lifetime SECONDS
no child-lifetime
ikev2 child-lifetime SECONDS
no ikev2 child-lifetime
```

### command_8
- mode: `config`
```config
child-pfs { off | [768-bit][1024-bit][1536-bit][2048-
bit][3072-bit] }
no child-pfs
ikev2 child-pfs { off | [768-bit][1024-bit][1536-
bit][2048-bit][3072-bit] }
no ikev2 child-pfs
```

### child-proposal enc { [3des-cbc][aes-cbc-
- mode: `config`
```config
child-proposal enc { [3des-cbc][aes-cbc-
128][aes-cbc-192][aes-cbc-256][aes-gcm-128-
```

### command_10
- mode: `config`
```config
child-proposal integrity { off | [md5][sha1][sha2-
256][sha2-384][sha2-512] }
no child-proposal integrity
ikev2 child-proposal integrity { off |
```

### dpd [interval SECONDS | off]
- mode: `config`
```config
dpd [interval SECONDS | off]
no dpd
ikev2 dpd [interval SECONDS | off]
no ikev2 dpd
```

### ipsec-mode { tunnel | transport }
- mode: `config`
```config
ipsec-mode { tunnel | transport }
no ipsec-mode
ikev2 ipsec-mode { tunnel | transport }
no ikev2 ipsec-mode
```

### local-authentication [eap-md5 | psk | rsa] [id
- mode: `config`
```config
local-authentication [eap-md5 | psk | rsa] [id
{ fqdn FQDN | keyid KEYID | ipv4 ADDRESS |
ipv6 ADDRESS | rfc822-addr MAILADDR } ]
no local-authentication
ikev2 local-authentication [eap-md5 | psk | rsa]
```

### local-ts {ipv4 | ipv6} [protocol PROTOCOL]
- mode: `config`
```config
local-ts {ipv4 | ipv6} [protocol PROTOCOL]
```

### nat-traversal [keepalive SECOND] [force] [off]
- mode: `config`
```config
nat-traversal [keepalive SECOND] [force] [off]
no nat-traversal
ikev2 nat-traversal [keepalive SECOND] [force]
```

### command_16
- mode: `config`
```config
negotiation-direction { initiator | responder | both }
no negotiation-direction
ikev2 negotiation-direction { initiator | responder |
both }
no ikev2 negotiation-direction
```

### nonce-size SIZE
- mode: `config`
```config
nonce-size SIZE
no nonce-size
ikev2 nonce-size SIZE
no ikev2 nonce-size
IKEv2
```

### outgoing-interface INTERFACE [NEXTHOP |
- mode: `config-if`
```config
outgoing-interface INTERFACE [NEXTHOP |
auto]
no outgoing-interface
ikev2 outgoing-interface INTERFACE
```

### remote-ts {ipv4 | ipv6} [protocol PROTOCOL]
- mode: `config`
```config
remote-ts {ipv4 | ipv6} [protocol PROTOCOL]
```

### retransmit count RETRIES interval { SECONDS |
- mode: `config`
```config
retransmit count RETRIES interval { SECONDS |
backoff }
no retransmit
ikev2 retransmit count RETRIES interval
{ SECONDS | backoff }
no ikev2 retransmit
```

### sa-lifetime SECONDS
- mode: `config`
```config
sa-lifetime SECONDS
no sa-lifetime
ikev2 sa-lifetime SECONDS
no ikev2 sa-lifetime
```

### sa-proposal dh { [768-bit][1024-bit][1536-
- mode: `config`
```config
sa-proposal dh { [768-bit][1024-bit][1536-
bit][2048-bit][3072-bit] }
no sa-proposal dh
ikev2 sa-proposal dh { [768-bit][1024-bit][1536-
bit][2048-bit][3072-bit] }
no ikev2 sa-proposal dh
```

### sa-proposal enc { [3des-cbc][aes-cbc-128][aes-
- mode: `config`
```config
sa-proposal enc { [3des-cbc][aes-cbc-128][aes-
cbc-192][aes-cbc-256][aes-gcm-128-16][aes-
gcm-256-16]}
no sa-proposal enc
ikev2 sa-proposal enc { [3des-cbc][aes-cbc-
128][aes-cbc-192][aes-cbc-256][aes-gcm-128-
```

### sa-proposal integrity { [md5][sha1][sha2-
- mode: `config`
```config
sa-proposal integrity { [md5][sha1][sha2-
256][sha2-384][sha2-512] }
no sa-proposal integrity
ikev2 sa-proposal integrity { [md5][sha1][sha2-
256][sha2-384][sha2-512] }
no ikev2 sa-proposal integrity
```

### sa-proposal prf { [md5][sha1][sha2-256][sha2-
- mode: `config`
```config
sa-proposal prf { [md5][sha1][sha2-256][sha2-
384][sha2-512] }
no sa-proposal prf
ikev2 sa-proposal prf { [md5][sha1][sha2-
256][sha2-384][sha2-512] }
no ikev2 sa-proposal prf
```

