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
- class-map
- policy-map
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
- 抽出コマンドテンプレート数: 20, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show class-map [<class-map名>]
- mode: `exec`
```config
show class-map [<class-map名>]
```

### class-map class-A
- mode: `config`
```config
class-map class-A
```

### show policy-map [<policy-map名>]
- mode: `exec`
```config
show policy-map [<policy-map名>]
```

### policy-map policy-A
- mode: `config`
```config
policy-map policy-A
```

### command_5
- mode: `exec`
```config
show policy-map interface [< インタフェース名 > < インタフェース番号> [{input | output} [<policy-map 名 >]]] [np]
```

### vlan-id 100 output(GigaEthernet 1/1)
- mode: `config`
```config
vlan-id 100 output(GigaEthernet 1/1)
```

### command_7
- mode: `exec`
```config
show policy-map interface lan output [vlan-id {<VLAN-ID> | any} | <policy-map 名 >
```

### command_8
- mode: `exec`
```config
show traffic-manager network classifier [{< インタフェース名> < インタフェース番号> [{{input | output} [detail] | detail}]
```

### show traffic-manager network memory
- mode: `exec`
```config
show traffic-manager network memory
```

### command_10
- mode: `exec`
```config
show traffic-manager network port [< インタフェース名 > < インタフェース番号 > | tunnel ] shared-bandwidth [<共有
```

### command_11
- mode: `config`
```config
Queue weight qlimit in use send packets drop packets
```

### command_12
- mode: `exec`
```config
show traffic-manager network resources[all | classifier | scheduler]
```

### command_13
- mode: `exec`
```config
show traffic-manager network to-host [protocol | reason | statistics]
```

### IPv6 ND 5
- mode: `config`
```config
IPv6 ND 5
IPv6 OSPF 0
```

### IPv6 DHCP 0
- mode: `config`
```config
IPv6 DHCP 0
```

### IPv6 route-unknown (0x20) 7
- mode: `config`
```config
IPv6 route-unknown (0x20) 7
```

### IPv6 route-error (0x22) 7
- mode: `config`
```config
IPv6 route-error (0x22) 7
```

### show traffic-manager extended port status
- mode: `exec`
```config
show traffic-manager extended port status
```

### command_19
- mode: `exec`
```config
show traffic-manager extended queue [< インタフェース名 > < インタフェース番号>]
```

### show policy-flag
- mode: `exec`
```config
show policy-flag
```

