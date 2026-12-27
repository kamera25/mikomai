---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: nat
category: configuration
command_type: configure
openconfig_paths:
- /nat
yang_modules:
- nat/openconfig-nat.yang
parent_index: openconfig/nat/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- nat
- yamaha
- napt
- pat
- masquerade
- ip nat
- translation
- rtx
- network
- address
- cmdref
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: nat | Mode: repo]
[OpenConfig: /nat]
[ParentIndex: openconfig/nat/INDEX.md]

# Yamaha RTX Network Address Translation (NAT) (cmdref)

## 共通概念
- OpenConfig領域: Network Address Translation (NAT) (/nat)
- 抽出コマンドテンプレート数: 22, 制約ルール数: 0

## コマンドテンプレート
### nat descriptor backward-compatibility type
- mode: `admin_config`
```config
nat descriptor backward-compatibility type
no nat descriptor backward-compatibility [type]
```

### command_2
- mode: `admin_config`
```config
ip interface nat descriptor nat_descriptor_list [reverse nat_descriptor_list]
ip pp nat descriptor nat_descriptor_list [reverse nat_descriptor_list]
ip tunnel nat descriptor nat_descriptor_list [reverse nat_descriptor_list]
no ip interface nat descriptor [nat_descriptor_list [reverse nat_descriptor_list]]
no ip pp nat descriptor [nat_descriptor_list [reverse nat_descriptor_list]]
no ip tunnel nat descriptor [nat_descriptor_list [reverse nat_descriptor_list]]
```

### command_3
- mode: `admin_config`
```config
nat descriptor type nat_descriptor type [hairpin=sw]
no nat descriptor type nat_descriptor [type [hairpin=sw]]
```

### command_4
- mode: `admin_config`
```config
nat descriptor address outer nat_descriptor outer_ipaddress_list
no nat descriptor address outer nat_descriptor [outer_ipaddress_list]
```

### command_5
- mode: `admin_config`
```config
nat descriptor address inner nat_descriptor inner_ipaddress_list
no nat descriptor address inner nat_descriptor [inner_ipaddress_list]
```

### command_6
- mode: `admin_config`
```config
nat descriptor static nat_descriptor id outer_ip=inner_ip [count]
nat descriptor static nat_descriptor id outer_ip=inner_ip/netmask
no nat descriptor static nat_descriptor id [outer_ip=inner_ip [count]]
```

### command_7
- mode: `admin_config`
```config
nat descriptor masquerade rlogin nat_descriptor use
no nat descriptor masquerade rlogin nat_descriptor [use]
```

### command_8
- mode: `admin_config`
```config
nat descriptor masquerade static nat_descriptor id inner_ip protocol [outer_port=]inner_port
no nat descriptor masquerade static nat_descriptor id [inner_ip protocol [outer_port=]inner_port]
```

### nat descriptor timer nat_descriptor time
- mode: `admin_config`
```config
nat descriptor timer nat_descriptor time
nat descriptor timer nat_descriptor protocol=protocol [port=port_range] time
nat descriptor timer nat_descriptor tcpfin time2
no nat descriptor timer nat_descriptor [time]
no nat descriptor timer nat_descriptor protocol=protocol [port=port_range] [time]
no nat descriptor timer nat_descriptor tcpfin [time2]
```

### command_10
- mode: `admin_config`
```config
nat descriptor masquerade incoming nat_descriptor action [ip_address]
no nat descriptor masquerade incoming nat_descriptor
```

### command_11
- mode: `admin_config`
```config
nat descriptor masquerade port range nat_descriptor port_range1 [port_range2 [port_range3 [port_range4]]]
no nat descriptor masquerade port range nat_descriptor [port_range1 [port_range2 [port_range3 [port_range4]]]]
```

### command_12
- mode: `admin_config`
```config
nat descriptor ftp port nat_descriptor port [port...]
no nat descriptor ftp port nat_descriptor [port...]
```

### command_13
- mode: `admin_config`
```config
nat descriptor masquerade unconvertible port nat_descriptor if-possible
nat descriptor masquerade unconvertible port nat_descriptor protocol port
no nat descriptor masquerade unconvertible port nat_descriptor protocol [port]
```

### nat descriptor log switch
- mode: `admin_config`
```config
nat descriptor log switch
no nat descriptor log
```

### nat descriptor sip nat_descriptor sip
- mode: `admin_config`
```config
nat descriptor sip nat_descriptor sip
no nat descriptor sip nat_descriptor
```

### nat descriptor masquerade remove df-bit remove
- mode: `admin_config`
```config
nat descriptor masquerade remove df-bit remove
no nat descriptor masquerade remove df-bit [remove]
```

### command_17
- mode: `admin_config`
```config
nat descriptor masquerade session limit nat_descriptor id limit
no nat descriptor masquerade session limit nat_descriptor id
```

### command_18
- mode: `admin_config`
```config
nat descriptor masquerade session limit total nat_descriptor limit
no nat descriptor masquerade session limit total nat_descriptor
```

### nat46 ip address pool ipaddress_list
- mode: `admin_config`
```config
nat46 ip address pool ipaddress_list
no nat46 ip address pool [ipaddress_list]
```

### nat46 ipv6 prefix prefix_id
- mode: `admin_config`
```config
nat46 ipv6 prefix prefix_id
no nat46 ipv6 prefix [prefix_id]
```

### nat46 static id ipv4_address ipv6_address
- mode: `admin_config`
```config
nat46 static id ipv4_address ipv6_address
no nat46 static id [[ipv4_address] ipv6_address]
```

### command_22
- mode: `exec`
```config
show status nat46 table [tunnel tunnel_num] [type]
```

