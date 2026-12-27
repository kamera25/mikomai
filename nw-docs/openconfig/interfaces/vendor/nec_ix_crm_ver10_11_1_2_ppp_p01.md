---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ppp_p01
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: interfaces
category: configuration
command_type: configure
openconfig_paths:
- /interfaces/interface
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- interfaces
- nec_ix
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- nec
- univerge
- addressing
- ppp
- crm
- ver10
- accounting
- authentication
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / PPP [1/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: PPP [1/3]

## コマンドテンプレート
### accounting list {default | LIST-NAME}
- mode: `config`
```config
accounting list {default | LIST-NAME}
no accounting list
```

### authentication accept PROTOCOL
- mode: `config`
```config
authentication accept PROTOCOL
no authentication accept
```

### authentication list {default | LIST-NAME}
- mode: `config`
```config
authentication list {default | LIST-NAME}
no authentication list
```

### authentication myname NAME
- mode: `config`
```config
authentication myname NAME
no authentication myname
```

### authentication password NAME PASSWORD
- mode: `config`
```config
authentication password NAME PASSWORD
no authentication password NAME
```

### authentication request PROTOCOL [callin]
- mode: `config`
```config
authentication request PROTOCOL [callin]
no authentication request
```

### authentication secret-password ENCRYPT
- mode: `config`
```config
authentication secret-password ENCRYPT
NAME PASSWORD
```

### authorization list {default|LIST-NAME}
- mode: `config`
```config
authorization list {default|LIST-NAME}
no authorization list
```

### chap challenge-timeout TIME
- mode: `config`
```config
chap challenge-timeout TIME
no chap challenge-timeout
```

### chap response-timeout TIME
- mode: `config`
```config
chap response-timeout TIME
no chap response-timeout
```

### chap retry COUNT
- mode: `config`
```config
chap retry COUNT
no chap retry
```

### echo
- mode: `config`
```config
echo
no echo
```

### ipcp ip-compression [slot NUMBER]
- mode: `config`
```config
ipcp ip-compression [slot NUMBER]
no ipcp ip-compression
```

### ipcp provide-remote-dns [PRIMARY-DNS-
- mode: `config`
```config
ipcp provide-remote-dns [PRIMARY-DNS-
ADDRESS [SECONDARY-DNS-ADDRESS]]
no ipcp provide-remote-dns [PRIMARY-DNS-
ADDRESS [SECONDARY-DNS-ADDRESS]]
```

### ipcp provide-ip-address {IP-ADDRESS
- mode: `config`
```config
ipcp provide-ip-address {IP-ADDRESS
| range LOW-ADDRESS HIGH-ADDRESS}
no ipcp provide-ip-address
```

### ipcp provide-static-ip-address NAME IP-
- mode: `config`
```config
ipcp provide-static-ip-address NAME IP-
ADDRESS
no ipcp provide-static-ip-address NAME
```

### ipcp request-local-dns
- mode: `config`
```config
ipcp request-local-dns
no ipcp request-local-dns
```

### ipcp send-ip-address
- mode: `config`
```config
ipcp send-ip-address
no ipcp send-ip-address
```

### ipv6cp send-interface-id
- mode: `config`
```config
ipv6cp send-interface-id
no ipv6cp send-interface-id
```

### ipv6cp suggest-interface-id
- mode: `config`
```config
ipv6cp suggest-interface-id
no ipv6cp suggest-interface-id
```

### lcp acfc
- mode: `config`
```config
lcp acfc
no lcp acfc
```

### lcp config-retry COUNT
- mode: `config`
```config
lcp config-retry COUNT
no lcp config-retry
```

### lcp echo-interval INTERVAL
- mode: `config`
```config
lcp echo-interval INTERVAL
no lcp echo-interval
```

### lcp echo-retry RETRY-COUNT
- mode: `config`
```config
lcp echo-retry RETRY-COUNT
no lcp echo-retry
```

### lcp magic-number
- mode: `config`
```config
lcp magic-number
no lcp magic-number
```

