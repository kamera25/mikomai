---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: bgp
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/bgp
yang_modules:
- bgp/openconfig-bgp-common-multiprotocol.yang
- bgp/openconfig-bgp-common-structure.yang
- bgp/openconfig-bgp-common.yang
- bgp/openconfig-bgp-errors.yang
- bgp/openconfig-bgp-global.yang
parent_index: openconfig/bgp/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- bgp
- yamaha
- neighbor
- peer-group
- as-number
- route-reflector
- ebgp
- rtx
- border
- gateway
- protocol
- cmdref
- ospf
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# Yamaha RTX Border Gateway Protocol (BGP) (cmdref)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 20, 制約ルール数: 0

## コマンドテンプレート
### bgp use use
- mode: `admin_config`
```config
bgp use use
no bgp use [use]
```

### command_2
- mode: `admin_config`
```config
bgp aggregate ip_address/mask filter filter_num ...
no bgp aggregate ip_address/mask [filter filter_num... ]
```

### command_3
- mode: `admin_config`
```config
bgp aggregate filter filter_num protocol [reject] kind ip_address/mask ...
no bgp aggregate filter filter_num [protocol [reject] kind ip_address/mask ...]
```

### ospf OSPF
- mode: `admin_config`
```config
ospf OSPF
bgp BGP
```

### bgp autonomous-system as
- mode: `admin_config`
```config
bgp autonomous-system as
no bgp autonomous-system [as]
```

### bgp router id ip_address
- mode: `admin_config`
```config
bgp router id ip_address
no bgp router id [ip_address]
```

### bgp preference preference
- mode: `admin_config`
```config
bgp preference preference
no bgp preference [preference]
```

### OSPF 2000
- mode: `admin_config`
```config
OSPF 2000
BGP 500
```

### bgp export remote_as filter filter_num ...
- mode: `admin_config`
```config
bgp export remote_as filter filter_num ...
bgp export aspath seq "aspath_regexp" filter filter_num ...
no bgp export remote_as [filter filter_num ...]
no bgp export aspath seq ["aspath_regexp" [filter filter_num ...]]
```

### command_10
- mode: `admin_config`
```config
bgp export filter filter_num [reject] kind ip_address/mask ... [parameter ]
no bgp export filter filter_num [[reject] kind ip_address/mask ... [parameter]]
```

### command_11
- mode: `admin_config`
```config
bgp import remote_as protocol [from_as] filter filter_num ...
no bgp import remote_as protocol [from_as] [filter filter_num ...]
```

### bgp configure refresh
- mode: `admin_config`
```config
bgp configure refresh
```

### command_13
- mode: `admin_config`
```config
bgp import filter filter_num [reject] kind ip_address/mask ... [parameter ...]
no bgp import filter filter_num [[reject] kind ip_address/mask ... [parameter ...]]
```

### command_14
- mode: `admin_config`
```config
bgp neighbor neighbor_id remote_as remote_address [parameter...]
no bgp neighbor neighbor_id [remote_as remote_address [parameter...]]
```

### command_15
- mode: `admin_config`
```config
bgp neighbor pre-shared-key neighbor_id text text_key
no bgp neighbor pre-shared-key neighbor_id [text text_key]
```

### bgp log log [log]
- mode: `admin_config`
```config
bgp log log [log]
no bgp log [log ...]
```

### command_17
- mode: `admin_config`
```config
bgp force-to-advertise remote_as ip_address/mask [parameter ...]
no bgp force-to-advertise remote_as ip_address/mask [parameter ... ]
```

### bgp reric interval time
- mode: `admin_config`
```config
bgp reric interval time
no bgp reric interval [time]
```

### bgp default med med
- mode: `admin_config`
```config
bgp default med med
no bgp default med [med]
```

### bgp export route selection rule rule
- mode: `admin_config`
```config
bgp export route selection rule rule
no bgp export route selection rule [rule]
```

