---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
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
- config
- class-map
- interface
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

# Furukawa Fitelnet Quality of Service (QoS) (cmd refe config)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 14, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### class-map <class-map名 >
- mode: `config`
```config
class-map <class-map名 >
no class-map <class-map名>
```

### interface GigaEthernet 2/1
- mode: `config-if`
```config
interface GigaEthernet 2/1
```

### policy-map policy-map-A
- mode: `config`
```config
policy-map policy-map-A
```

### class-map class-map-A
- mode: `config`
```config
class-map class-map-A
```

### policy-map <policy-map名>
- mode: `config`
```config
policy-map <policy-map名>
no policy-map <policy-map名>
```

### command_6
- mode: `config`
```config
queue { besteffort | express | normal < キュー ID> }
no queue [{ besteffort | express | normal < キューID> }]
```

### bfd 4
- mode: `config`
```config
bfd 4
dhcp 0
```

### ntp 1
- mode: `config`
```config
ntp 1
ospf 0
```

### snmp 1
- mode: `config`
```config
snmp 1
```

### vrrp 4
- mode: `config`
```config
vrrp 4
```

### command_11
- mode: `config`
```config
queue normal < キューID> rate {< レート > | weight <WFQ 重み>}
no queue normal < キューID> rate [{< レート > | weight <WFQ 重み >}]
```

### command_12
- mode: `config`
```config
queue {besteffort | express | normal < キューID>} limit < 最大キュー長>
no queue {besteffort | express | normal < キューID>} limit [< 最大キュー長>[byte < 最大バイト長 >]]
```

### queue express limit 10
- mode: `config`
```config
queue express limit 10
queue normal 0 limit 0
queue normal 1 limit 0
queue normal 2 limit 0
queue normal 3 limit 0
queue normal 4 limit 0
queue normal 5 limit 0
queue besteffort limit base 1
```

### command_14
- mode: `config`
```config
queue {besteffort | express | normal < キューID>} limit {base < 倍数 > | <packets>}
no queue {besteffort | express | normal < キューID>} limit [{base [<倍数>] | <packets>}]
```

