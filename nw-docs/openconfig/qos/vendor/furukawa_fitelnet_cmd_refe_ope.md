---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- qos
- furukawa_fitelnet
- classifier
- queue
- scheduler
- policer
- shaper
- furukawa
- fitelnet
- quality
- service
- cmd
- refe
- ope
- show
- clear
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: qos | Mode: repo]
[OpenConfig: /qos]
[ParentIndex: openconfig/qos/INDEX.md]

# Furukawa Fitelnet Quality of Service (QoS) (cmd refe ope)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 19, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show class-map [<class-map名>]
- mode: `exec`
```config
show class-map [<class-map名>]
```

### command_2
- mode: `config-if`
```config
clear policy-map interface [< インタフェース名> < インタフェース番号> [{input | output} [<policy-map 名>]]]
```

### command_3
- mode: `config-if`
```config
clear policy-map interface lan output [vlan-id {<VLAN-ID> | any} | <policy-map 名 >]
605
```

### show policy-map [<policy-map名>]
- mode: `exec`
```config
show policy-map [<policy-map名>]
```

### command_5
- mode: `exec`
```config
show policy-map interface [< インタフェース名 > < インタフェース番号> [{input | output} [<policy-map 名 >]]] [np]
```

### command_6
- mode: `exec`
```config
show policy-map interface lan output [vlan-id {<VLAN-ID> | any} | <policy-map 名 >
```

### command_7
- mode: `config`
```config
clear traffic-manager extended queue [< インタフェース名> < インタフェース番号 >]
```

### clear traffic-manager network to-host statistics
- mode: `config`
```config
clear traffic-manager network to-host statistics
```

### bandwidth ID>]
- mode: `config`
```config
bandwidth ID>]
clear traffic-manager network port [< インタフェース名> < インタフェース番号 > | tunnel ] shared-bandwidth [<共有
```

### command_10
- mode: `exec`
```config
show traffic-manager network classifier [{< インタフェース名> < インタフェース番号> [{{input | output} [detail] | detail}]
| to-host}]
613
```

### show traffic-manager network memory
- mode: `exec`
```config
show traffic-manager network memory
```

### bandwidth ID>] [detail]
- mode: `config`
```config
bandwidth ID>] [detail]
show traffic-manager network port [< インタフェース名 > < インタフェース番号 > | tunnel ] shared-bandwidth [<共有
```

### command_13
- mode: `exec`
```config
show traffic-manager network resources[all | classifier | scheduler]
```

### command_14
- mode: `exec`
```config
show traffic-manager network to-host [protocol | reason | statistics]
```

### clear traffic-manager extended port status
- mode: `config`
```config
clear traffic-manager extended port status
```

### show traffic-manager extended port status
- mode: `exec`
```config
show traffic-manager extended port status
```

### command_17
- mode: `exec`
```config
show traffic-manager extended queue [< インタフェース名 > < インタフェース番号>]
```

### policy-flag < フラグ番号 > <状態>
- mode: `config`
```config
policy-flag < フラグ番号 > <状態>
```

### show policy-flag
- mode: `exec`
```config
show policy-flag
```

