---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ppp_p02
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
- lcp
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / PPP [2/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: PPP [2/3]

## コマンドテンプレート
### lcp nak-retry COUNT
- mode: `config`
```config
lcp nak-retry COUNT
no lcp nak-retry
```

### lcp mru LENGTH [force]
- mode: `config`
```config
lcp mru LENGTH [force]
no lcp mru
```

### lcp pfc
- mode: `config`
```config
lcp pfc
7-11
no lcp pfc
```

### lcp retry-timer TIME
- mode: `config`
```config
lcp retry-timer TIME
no lcp retry-timer
```

### lcp terminate-retry COUNT
- mode: `config`
```config
lcp terminate-retry COUNT
no lcp terminate-retry
```

### multilink bandwidth-on-demand MODE
- mode: `config`
```config
multilink bandwidth-on-demand MODE
no multilink bandwidth-on-demand
```

### multilink enable
- mode: `config`
```config
multilink enable
no multilink enable
```

### multilink endpoint
- mode: `config`
```config
multilink endpoint
no multilink endpoint
```

### multilink fragment-delay DELAY
- mode: `config`
```config
multilink fragment-delay DELAY
no multilink fragment-delay
```

### multilink interleave
- mode: `config`
```config
multilink interleave
no multilink interleave
```

### multilink load-threshold HIGH-THRESHOLD
- mode: `config`
```config
multilink load-threshold HIGH-THRESHOLD
PPP
LOW-THRESHOLD
no multilink load-threshold
```

### multilink max-links NUMBER
- mode: `config`
```config
multilink max-links NUMBER
no multilink max-links
```

### multilink min-links NUMBER
- mode: `config`
```config
multilink min-links NUMBER
no multilink min-links [NUMBER]
```

### multilink sequence-num-length LENGTH
- mode: `config`
```config
multilink sequence-num-length LENGTH
no multilink sequence-num-length
```

### ncp config-retry COUNT
- mode: `config`
```config
ncp config-retry COUNT
no ncp config-retry
```

### ncp nak-retry COUNT
- mode: `config`
```config
ncp nak-retry COUNT
no ncp nak-retry
```

### ncp retry-timer TIME
- mode: `config`
```config
ncp retry-timer TIME
no ncp retry-timer
```

### ncp terminate-retry COUNT
- mode: `config`
```config
ncp terminate-retry COUNT
no ncp terminate-retry
```

### pap max-request COUNT
- mode: `config`
```config
pap max-request COUNT
no pap max-request
```

### pap request-timeout TIME
- mode: `config`
```config
pap request-timeout TIME
no pap request-timeout
PPP
```

### pap retry-timeout TIME
- mode: `config`
```config
pap retry-timeout TIME
no pap retry-timeout
```

### ppp binding PROFILE-NAME
- mode: `config`
```config
ppp binding PROFILE-NAME
no ppp binding [PROFILE-NAME]
```

### ppp profile PROFILE-NAME
- mode: `config`
```config
ppp profile PROFILE-NAME
no ppp profile PROFILE-NAME
```

### tcp-mss MSS
- mode: `config`
```config
tcp-mss MSS
no tcp-mss
```

### show ppp [INTERFACE]
- mode: `exec`
```config
show ppp [INTERFACE]
```

