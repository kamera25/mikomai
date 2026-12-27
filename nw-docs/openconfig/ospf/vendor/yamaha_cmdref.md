---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: ospf
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/ospfv2
yang_modules:
- ospf/openconfig-ospf-area-interface.yang
- ospf/openconfig-ospf-area.yang
- ospf/openconfig-ospf-common.yang
- ospf/openconfig-ospf-global.yang
- ospf/openconfig-ospf-policy.yang
parent_index: openconfig/ospf/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- ospf
- yamaha
- ospfv2
- ospfv3
- area
- router-id
- lsa
- rtx
- cmdref
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# Yamaha RTX OSPFv2 / OSPFv3 (cmdref)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 29, 制約ルール数: 0

## コマンドテンプレート
### ospf configure refresh
- mode: `admin_config`
```config
ospf configure refresh
```

### ospf use use
- mode: `admin_config`
```config
ospf use use
no ospf use [use]
```

### ospf preference preference
- mode: `admin_config`
```config
ospf preference preference
no ospf preference [preference]
```

### ospf router id router-id
- mode: `admin_config`
```config
ospf router id router-id
no ospf router id [router-id]
```

### ospf export from ospf [filter filter_num...]
- mode: `admin_config`
```config
ospf export from ospf [filter filter_num...]
no ospf export from ospf [filter filter_num...]
```

### ospf import from protocol [filter filter_num...]
- mode: `admin_config`
```config
ospf import from protocol [filter filter_num...]
no ospf import from protocol [filter filter_num...]
```

### command_7
- mode: `admin_config`
```config
ospf export filter filter_num [nr] kind ip_address/mask...
no ospf export filter filter_num [...]
```

### command_8
- mode: `admin_config`
```config
ospf import filter filter_num [nr] kind ip_address/mask... [parameter...].
no ospf import filter filter_num [[not] kind ip_address/mask... [parameter...]]
```

### ospf area area [auth=auth] [stub [cost=cost]]
- mode: `admin_config`
```config
ospf area area [auth=auth] [stub [cost=cost]]
no ospf area area [auth=auth] [stub [cost=cost]]
```

### ospf area network area network/mask [restrict]
- mode: `admin_config`
```config
ospf area network area network/mask [restrict]
no ospf area network area network/mask [restrict]
```

### ospf area stubhost area host [cost cost]
- mode: `admin_config`
```config
ospf area stubhost area host [cost cost]
no ospf area stubhost area host
```

### ospf virtual-link router_id area [parameters...]
- mode: `admin_config`
```config
ospf virtual-link router_id area [parameters...]
no ospf virtual-link router_id [area [parameters...]]
```

### ip interface ospf area area [parameters...]
- mode: `admin_config`
```config
ip interface ospf area area [parameters...]
ip pp ospf area area [parameters...]
ip tunnel ospf area area [parameters...]
no ip interface ospf area [area [parameters...]]
no ip pp ospf area [area [parameters...]]
no ip tunnel ospf area [area [parameters...]]
```

### ip interface ospf neighbor ip_address [eligible]
- mode: `admin_config`
```config
ip interface ospf neighbor ip_address [eligible]
ip pp ospf neighbor ip_address [eligible]
ip tunnel ospf neighbor ip_address [eligible]
no ip interface ospf neighbor ip_address [eligible]
no ip pp ospf neighbor ip_address [eligible]
no ip tunnel ospf neighbor ip_address [eligible]
```

### ospf merge equal cost stub merge
- mode: `admin_config`
```config
ospf merge equal cost stub merge
no ospf merge equal cost stub
```

### ospf log log [log...]
- mode: `admin_config`
```config
ospf log log [log...]
no ospf log [log...]
```

### ospf reric interval time
- mode: `admin_config`
```config
ospf reric interval time
no ospf reric interval [time]
```

### ipv6 ospf configure refresh
- mode: `admin_config`
```config
ipv6 ospf configure refresh
```

### ipv6 ospf use use
- mode: `admin_config`
```config
ipv6 ospf use use
no ipv6 ospf use [use]
```

### ipv6 ospf router id router-id
- mode: `admin_config`
```config
ipv6 ospf router id router-id
no ipv6 ospf router id [router-id]
```

### ipv6 ospf area area [stub [cost=cost]]
- mode: `admin_config`
```config
ipv6 ospf area area [stub [cost=cost]]
no ipv6 ospf area area [stub [cost=cost]]
```

### command_22
- mode: `admin_config`
```config
ipv6 ospf area network area ipv6_prefix/prefix_len [restrict]
no ipv6 ospf area network area ipv6_prefix/prefix_len [restrict]
```

### ipv6 interface ospf area area [parameters ...]
- mode: `admin_config`
```config
ipv6 interface ospf area area [parameters ...]
ipv6 pp ospf area area [parameters...]
ipv6 tunnel ospf area area [parameters...]
no ipv6 interface ospf area [area [parameters...]]
no ipv6 pp ospf area [area [parameters...]]
no ipv6 tunnel ospf area [area [parameters...]]
```

### command_24
- mode: `admin_config`
```config
ipv6 ospf virtual-link router_id area [parameters ...]
no ipv6 ospf virtual-link router_id [area [parameters...]]
```

### ipv6 ospf preference preference
- mode: `admin_config`
```config
ipv6 ospf preference preference
no ipv6 ospf preference [preference]
```

### ipv6 ospf export from ospf filter filter_num ...
- mode: `admin_config`
```config
ipv6 ospf export from ospf filter filter_num ...
no ipv6 ospf export from ospf [filter filter_num...]
```

### command_27
- mode: `admin_config`
```config
ipv6 ospf export filter filter_num [nr] kind ipv6_prefix/prefix_len ...
no ipv6 ospf export filter filter_num[...]
```

### command_28
- mode: `admin_config`
```config
ipv6 ospf import from protocol [filter filter_num ...]
no ipv6 ospf import from protocol [filter filter_num...]
```

### ipv6 ospf log log ...
- mode: `admin_config`
```config
ipv6 ospf log log ...
no ipv6 ospf log [log...]
```

