---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-nec_ix-crm_ver10_11_1_2-dynamic_qos
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: qos
category: configuration
command_type: configure
openconfig_paths:
- /qos
yang_modules:
- qos/openconfig-qos-elements.yang
- qos/openconfig-qos-interfaces.yang
- qos/openconfig-qos-mem-mgmt.yang
- qos/openconfig-qos-types.yang
- qos/openconfig-qos.yang
parent_index: openconfig/qos/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- qos
- nec_ix
- classifier
- queue
- scheduler
- policer
- shaper
- nec
- univerge
- quality
- service
- ダイナミックqos
- crm
- ver10
- dynamic-qos
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: qos | Mode: repo]
[OpenConfig: /qos]
[ParentIndex: openconfig/qos/INDEX.md]

# NEC UNIVERGE IX Quality of Service (QoS) / ダイナミックQoS (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 7, 制約ルール数: 0
- 章: ダイナミックQoS

## コマンドテンプレート
### dynamic-qos detect-rate
- mode: `config`
```config
dynamic-qos detect-rate
start START-RATE {gbps|kbps|mbps}
```

### dynamic-qos detect-size
- mode: `config`
```config
dynamic-qos detect-size
start START-SIZE {gbyte|kbyte|mbyte}
```

### dynamic-qos resume
- mode: `config`
```config
dynamic-qos resume
```

### dynamic-qos suspend SUSPEND-TIME
- mode: `config`
```config
dynamic-qos suspend SUSPEND-TIME
```

### show dynamic-qos status [datetime]
- mode: `exec`
```config
show dynamic-qos status [datetime]
```

### clear dynamic-qos counter
- mode: `config`
```config
clear dynamic-qos counter
```

### clear dynamic-qos status
- mode: `config`
```config
clear dynamic-qos status
```

