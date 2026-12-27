---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: sampling-nec_ix-crm_ver10_11_1_2
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: sampling
category: operational
command_type: configure
openconfig_paths:
- /sampling
yang_modules:
- sampling/openconfig-sampling-sflow.yang
- sampling/openconfig-sampling.yang
parent_index: openconfig/sampling/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- sampling
- nec_ix
- sflow
- netflow
- サンプリング
- nec
- univerge
- traffic
- crm
- ver10
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: sampling | Mode: repo]
[OpenConfig: /sampling]
[ParentIndex: openconfig/sampling/INDEX.md]

# NEC UNIVERGE IX Traffic Sampling (sFlow) (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Traffic Sampling (sFlow) (/sampling)
- 抽出コマンドテンプレート数: 15, 制約ルール数: 0

## コマンドテンプレート
### sflow agent {ip|ipv6} IP-ADDRESS
- mode: `config`
```config
sflow agent {ip|ipv6} IP-ADDRESS
no sflow agent
```

### sflow collector {ip|ipv6} IP-ADDRESS [UDP-
- mode: `config`
```config
sflow collector {ip|ipv6} IP-ADDRESS [UDP-
PORT]
no sflow collector
```

### sflow max-datagram-size SIZE
- mode: `config`
```config
sflow max-datagram-size SIZE
no sflow max-datagram-size
```

### sflow max-header-size SIZE
- mode: `config`
```config
sflow max-header-size SIZE
no sflow max-header-size
```

### sflow polling-interval INTERVAL
- mode: `config`
```config
sflow polling-interval INTERVAL
no sflow polling-interval
```

### sflow sampling-rate RATE DIRECTION
- mode: `config`
```config
sflow sampling-rate RATE DIRECTION
no sflow sampling-rate [RATE DEIRECTION]
sFlow
```

### show sflow information
- mode: `exec`
```config
show sflow information
```

### clear sflow statistics
- mode: `config`
```config
clear sflow statistics
```

### show app-analytics address-cache
- mode: `exec`
```config
show app-analytics address-cache
```

### NAME]
- mode: `config`
```config
NAME]
show app-analytics database [APPLICATION-
```

### show app-analytics session-cache
- mode: `exec`
```config
show app-analytics session-cache
```

### show app-analytics statistics [detail]
- mode: `exec`
```config
show app-analytics statistics [detail]
```

### app-analytics metrics max-entry ENTRY
- mode: `config`
```config
app-analytics metrics max-entry ENTRY
no app-analytics metrics max-entry
```

### show app-analytics status
- mode: `exec`
```config
show app-analytics status
```

### clear app-analytics statistics
- mode: `config`
```config
clear app-analytics statistics
```

