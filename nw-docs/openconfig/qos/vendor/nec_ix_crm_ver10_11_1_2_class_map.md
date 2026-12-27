---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-nec_ix-crm_ver10_11_1_2-class_map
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
- クラスマップ
- crm
- ver10
- class-map
- match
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

# NEC UNIVERGE IX Quality of Service (QoS) / クラスマップ (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0
- 章: クラスマップ

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### class-map [match-all | match-any] CLASS-MAP-
- mode: `config`
```config
class-map [match-all | match-any] CLASS-MAP-
NAME
no class-map CLASS-MAP-NAME
```

### match access-list ACCESS-LIST-NAME
- mode: `config`
```config
match access-list ACCESS-LIST-NAME
```

### match any [high|medium|normal|low|sub-a|sub-
- mode: `config`
```config
match any [high|medium|normal|low|sub-a|sub-
b|sub-c|sub-d]
no match any
```

### match cos COS-VALUE
- mode: `config`
```config
match cos COS-VALUE
```

### match input-interface INTERFACE-NAME
- mode: `config-if`
```config
match input-interface INTERFACE-NAME
```

### match ip access-list ACCESS-LIST-NAME [cos
- mode: `config`
```config
match ip access-list ACCESS-LIST-NAME [cos
COS-VALUE] [high|medium|normal|low|sub-
a|sub-b|sub-c|sub-d]
no match ip access-list ACCESS-LIST-NAME
```

### match ipv6 access-list ACCESS-LIST-NAME[cos
- mode: `config`
```config
match ipv6 access-list ACCESS-LIST-NAME[cos
COS-VALUE][high|medium|normal|low|sub-
a|sub-b|sub-c|sub-d]
no match ipv6 access-list ACCESS-LIST-NAME
```

### match local-generate-packet
- mode: `config`
```config
match local-generate-packet
```

### match ngn INTERFACE-NAME [qos-group
- mode: `config`
```config
match ngn INTERFACE-NAME [qos-group
QOS-GROUP] [high|medium|normal|low|sub-
a|sub-b|sub-c|sub-d]
no match ngn INTERFACE-NAME [qos-group
QOS-GROUP]
```

### match qos-group QOS-GROUP
- mode: `config`
```config
match qos-group QOS-GROUP
```

### match rtp port LOWEST-UDP-PORT RANGE-
- mode: `config`
```config
match rtp port LOWEST-UDP-PORT RANGE-
OF-PORTS [high|medium|normal|low|sub-
a|sub-b|sub-c|sub-d]
no match rtp port [LOWEST-UDP-PORT]
```

### show class-map [CLASS-MAP-NAME]
- mode: `exec`
```config
show class-map [CLASS-MAP-NAME]
```

