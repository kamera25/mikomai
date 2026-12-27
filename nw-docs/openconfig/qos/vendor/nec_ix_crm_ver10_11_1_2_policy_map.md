---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-nec_ix-crm_ver10_11_1_2-policy_map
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
- ポリシーマップ
- crm
- ver10
- bandwidth
- class
- policy-map
- priority
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: qos | Mode: repo]
[OpenConfig: /qos]
[ParentIndex: openconfig/qos/INDEX.md]

# NEC UNIVERGE IX Quality of Service (QoS) / ポリシーマップ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 16, 制約ルール数: 0
- 章: ポリシーマップ

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### bandwidth {[mbps] BW-RATIO-VALUE|percent
- mode: `config`
```config
bandwidth {[mbps] BW-RATIO-VALUE|percent
BW-PERCENT-VALUE}
no bandwidth
```

### class {CLASS-NAME|class-default|class-
- mode: `config`
```config
class {CLASS-NAME|class-default|class-
dynamic|class-local}
no class {CLASS-NAME|class-default|class-
dynamic|class-local}
```

### policy-map POLICY-MAP-NAME
- mode: `config`
```config
policy-map POLICY-MAP-NAME
no policy-map POLICY-MAP-NAME
```

### priority [[mbps] BW-RATIO-VALUE | percent BW-
- mode: `config`
```config
priority [[mbps] BW-RATIO-VALUE | percent BW-
PERCENT-VALUE ] [ BE ]
no priority
```

### queue-limit [HIGH [MEDIUM [NORMAL [LOW
- mode: `config`
```config
queue-limit [HIGH [MEDIUM [NORMAL [LOW
```

### set cos COS-VALUE
- mode: `config`
```config
set cos COS-VALUE
no set cos [COS-VALUE]
```

### set ip dscp IP-DSCP
- mode: `config`
```config
set ip dscp IP-DSCP
no set ip dscp [IP-DSCP]
```

### set ip precedence IP-PRECEDENCE
- mode: `config`
```config
set ip precedence IP-PRECEDENCE
no set ip precedence [IP-PRECEDENCE]
```

### set ipv6 dscp IP-DSCP
- mode: `config`
```config
set ipv6 dscp IP-DSCP
no set ipv6 dscp [IP-DSCP]
```

### set ipv6 precedence IP-PRECEDENCE
- mode: `config`
```config
set ipv6 precedence IP-PRECEDENCE
no set ipv6 precedence [IP-PRECEDENCE]
```

### set qos-group QOS-GROUP
- mode: `config`
```config
set qos-group QOS-GROUP
no set qos-group [QOS-GROUP]
```

### shape [kbps | mbps] CIR [BC [BE]]
- mode: `config`
```config
shape [kbps | mbps] CIR [BC [BE]]
shape ngn INTERFACE-NAME [NGN-TC]
no shape
```

### show policy-map [POLICY-MAP-NAME]
- mode: `exec`
```config
show policy-map [POLICY-MAP-NAME]
```

### show policy-map interface [INTERFACE-NAME]
- mode: `exec`
```config
show policy-map interface [INTERFACE-NAME]
show policy-map summary [INTERFACE-NAME]
```

### clear policy-map interface [INTERFACE-NAME]
- mode: `config-if`
```config
clear policy-map interface [INTERFACE-NAME]
```

### clear policy-map statistics [INTERFACE-NAME]
- mode: `config`
```config
clear policy-map statistics [INTERFACE-NAME]
```

