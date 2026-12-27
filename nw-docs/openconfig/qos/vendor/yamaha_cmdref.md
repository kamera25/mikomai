---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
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
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- qos
- yamaha
- classifier
- queue
- scheduler
- policer
- shaper
- rtx
- quality
- service
- cmdref
- speed
- ppp
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: qos | Mode: repo]
[OpenConfig: /qos]
[ParentIndex: openconfig/qos/INDEX.md]

# Yamaha RTX Quality of Service (QoS) (cmdref)

## 共通概念
- OpenConfig領域: Quality of Service (QoS) (/qos)
- 抽出コマンドテンプレート数: 12, 制約ルール数: 0

## コマンドテンプレート
### speed interface speed
- mode: `admin_config`
```config
speed interface speed
speed pp speed
no speed interface [speed]
no speed pp [speed]
```

### command_2
- mode: `admin_config`
```config
queue class filter num class1[/class2] [cos=cos] ip src_addr [dest_addr [protocol [src_port [dest_port]]]]
queue class filter num class1[/class2] [cos=cos] ipv6 src_addr [dest_addr [protocol [src_port [dest_port]]]]
queue class filter num precedence [mapping=prec:class [,prec:class...]] [cos=cos] ip src_addr [dest_addr [protocol
```

### queue interface type type [shaping-level=level]
- mode: `admin_config`
```config
queue interface type type [shaping-level=level]
queue pp type type
no queue interface type [type]
no queue pp type [type]
```

### ppp mp interleave [delay] switch
- mode: `admin_config`
```config
ppp mp interleave [delay] switch
no ppp mp interleave [[delay] switch]
```

### queue interface class filter list filter_list
- mode: `admin_config`
```config
queue interface class filter list filter_list
queue pp class filter list filter_list
queue tunnel class filter list filter_list
no queue interface class filter list [filter_list]
no queue pp class filter list [filter_list]
no queue tunnel class filter list [filter_list]
```

### command_6
- mode: `admin_config`
```config
queue interface length len1 [len2...lenN] [drop-threshold=dthreshold-mid[,dthreshold-high]]
queue pp length len1 [len2...len16]
no queue interface length [len1...]
no queue pp length [len1...]
```

### command_7
- mode: `admin_config`
```config
queue interface length secondary [primary=primary_class] len1 [len2 ...len4]
no queue interface length secondary [primary=primary_class...]
```

### queue interface default class class0
- mode: `admin_config`
```config
queue interface default class class0
queue pp default class class1
queue tunnel default class class0
no queue interface default class [class0]
no queue pp default class [class1]
no queue tunnel default class [class0]
```

### command_9
- mode: `admin_config`
```config
queue interface default class secondary [primary=primary_class] class
queue tunnel default class secondary [primary=primary_class] class
no queue interface default class secondary [primary=primary_class...]
no queue tunnel default class secondary [primary=primary_class...]
```

### command_10
- mode: `admin_config`
```config
queue interface class property class bandwidth=bandwidth
queue interface class property class type=type
queue pp class property class bandwidth=bandwidth [parent=parent] [borrow=borrow] [maxburst=maxburst]
```

### command_11
- mode: `admin_config`
```config
queue interface class control class [except ip_address ...] [option=value ...]
no queue interface class control class [except ip_address...]
```

### queue length auto-config go
- mode: `admin_config`
```config
queue length auto-config go
```

