---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-nec_ix-crm_ver10_11_1_2-qos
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
- crm
- ver10
- output-buffer
- output-delay
- service-policy
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: qos | Mode: repo]
[OpenConfig: /qos]
[ParentIndex: openconfig/qos/INDEX.md]

# NEC UNIVERGE IX Quality of Service (QoS) / QoS (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 6, 制約ルール数: 0
- 章: QoS

## コマンドテンプレート
### output-buffer BUFFER-SIZE
- mode: `config`
```config
output-buffer BUFFER-SIZE
no output-buffer [BUFFER-SIZE]
```

### output-delay DELAY-TIME
- mode: `config`
```config
output-delay DELAY-TIME
no output-delay [DELAY-TIME]
```

### service-policy enable
- mode: `config`
```config
service-policy enable
no service-policy enable
```

### service-policy input POLICY-MAP-NAME
- mode: `config`
```config
service-policy input POLICY-MAP-NAME
no service-policy input
```

### service-policy output { POLICY-MAP-NAME |
- mode: `config`
```config
service-policy output { POLICY-MAP-NAME |
default-policy-map-ngn }
no service-policy output
```

### traffic-shape rate [kbps | mbps] CIR [BC [BE]]
- mode: `config`
```config
traffic-shape rate [kbps | mbps] CIR [BC [BE]]
no traffic-shape rate
```

