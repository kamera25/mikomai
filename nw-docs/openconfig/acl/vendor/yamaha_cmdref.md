---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: acl
category: configuration
command_type: configure
openconfig_paths:
- /acl
yang_modules:
- acl/openconfig-acl.yang
- acl/openconfig-icmpv4-types.yang
- acl/openconfig-icmpv6-types.yang
- acl/openconfig-packet-match-types.yang
- acl/openconfig-packet-match.yang
parent_index: openconfig/acl/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- acl
- yamaha
- access-list
- filter
- permit
- deny
- firewall
- rtx
- access
- control
- lists
- cmdref
- ethernet
- show
- url
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# Yamaha RTX Access Control Lists (ACL) (cmdref)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 23, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### ethernet interface filter dir list
- mode: `admin_config`
```config
ethernet interface filter dir list
no ethernet interface filter dir [list]
```

### show status ethernet filter type [scope]
- mode: `exec`
```config
show status ethernet filter type [scope]
```

### url filter id kind keyword [src_addr[/mask]]
- mode: `admin_config`
```config
url filter id kind keyword [src_addr[/mask]]
no url filter id
```

### url interface filter dir list
- mode: `admin_config`
```config
url interface filter dir list
url pp filter dir list
url tunnel filter dir list
no url interface filter dir
no url pp filter dir
no url tunnel filter dir
```

### url filter port list
- mode: `admin_config`
```config
url filter port list
no url filter port
```

### url filter use switch
- mode: `admin_config`
```config
url filter use switch
no url filter use
```

### url filter reject redirect
- mode: `admin_config`
```config
url filter reject redirect
url filter reject redirect url
url filter reject off
no url filter reject [action]
```

### url filter log switch
- mode: `admin_config`
```config
url filter log switch
no url filter log
```

### command_9
- mode: `admin_config`
```config
url filter external-database use [reputation reputation_name] [category category_name]
no url filter external-database use
```

### url filter external-database server address port
- mode: `admin_config`
```config
url filter external-database server address port
no url filter external-database server
```

### command_11
- mode: `admin_config`
```config
url filter external-database proxy server address [port]
no url filter external-database proxy server
```

### command_12
- mode: `admin_config`
```config
url filter external-database category num kind category_list [src_addr[/mask]]
no url filter external-database category num
```

### url filter external-database access failure type
- mode: `admin_config`
```config
url filter external-database access failure type
no url filter external-database access failure
```

### command_14
- mode: `admin_config`
```config
url filter external-database reject redirect [url]
url filter external-database reject redirect url
url filter external-database reject redirect off
no url filter external-database reject
```

### command_15
- mode: `admin_config`
```config
url filter external-database ipaddress access type
no url filter external-database ipaddress access
```

### command_16
- mode: `admin_config`
```config
url filter external-database lookup specified extension switch
no url filter external-database lookup specified extension [switch]
```

### command_17
- mode: `admin_config`
```config
url filter external-database lookup specified extension list [+|-]extension [..]
no url filter external-database lookup specified extension list [..]
```

### url filter external-database log switch
- mode: `admin_config`
```config
url filter external-database log switch
no url filter external-database log
```

### url filter external-database register url url
- mode: `admin_config`
```config
url filter external-database register url url
no url filter external-database register url
```

### url filter external-database id name [id]
- mode: `admin_config`
```config
url filter external-database id name [id]
no url filter external-database id name
```

### command_21
- mode: `admin_config`
```config
url filter external-database id activate go [database]
```

### command_22
- mode: `admin_config`
```config
url filter external-database id check go [database]
```

### command_23
- mode: `admin_config`
```config
url filter external-database auth retry interval [retry]
no url filter external-database auth retry
```

