---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: policy-nec_ix-crm_ver10_11_1_2
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: policy
category: configuration
command_type: configure
openconfig_paths:
- /routing-policy
yang_modules:
- policy/openconfig-policy-types.yang
- policy/openconfig-routing-policy.yang
parent_index: openconfig/policy/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- policy
- nec_ix
- routing-policy
- route-map
- prefix-list
- prefix-set
- community
- nec
- univerge
- routing
- crm
- ver10
- match
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: policy | Mode: repo]
[OpenConfig: /routing-policy]
[ParentIndex: openconfig/policy/INDEX.md]

# NEC UNIVERGE IX Routing Policy (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Routing Policy (/routing-policy)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0

## コマンドテンプレート
### match community { COMMUNITY-NUMBER | no-
- mode: `config`
```config
match community { COMMUNITY-NUMBER | no-
advertise | no-export | no-export-subconfed }
```

### match interface INTERFACE
- mode: `config-if`
```config
match interface INTERFACE
no match interface [INTERFACE]
```

### match ip address {access-list ACCESS-LIST |
- mode: `config`
```config
match ip address {access-list ACCESS-LIST |
prefix-list PREFIX-LIST}
no match ip address {access-list [ACCESS-LIST]
| prefix-list [PREFIX-LIST]}
```

### match ip next-hop prefix-list PREFIX-LIST
- mode: `config`
```config
match ip next-hop prefix-list PREFIX-LIST
no match ip next-hop prefix-list [PREFIX-LIST]
```

### match ip url-offload PROFILE-NAME
- mode: `config`
```config
match ip url-offload PROFILE-NAME
```

### match ipv6 address { access-list ACCESS-LIST |
- mode: `config`
```config
match ipv6 address { access-list ACCESS-LIST |
prefix-list PREFIX-LIST }
23-4
no match ipv6 address { access-list [ ACCESS-
LIST ] | prefix-list [ PREFIX-LIST ]}
```

### match ipv6 next-hop prefix-list PREFIX-LIST
- mode: `config`
```config
match ipv6 next-hop prefix-list PREFIX-LIST
no match ipv6 next-hop prefix-list [PREFIX-LIST]
```

### match metric METRIC
- mode: `config`
```config
match metric METRIC
no match metric [METRIC]
```

### match tag TAG
- mode: `config`
```config
match tag TAG
no match tag [TAG]
```

### route-map ROUTE-MAP-NAME [permit | deny]
- mode: `config`
```config
route-map ROUTE-MAP-NAME [permit | deny]
```

### set as-path prepend [ASs]
- mode: `config`
```config
set as-path prepend [ASs]
no set as-path prepend [ASs]
```

### set community { COMMUNITY-NUMBER | no-
- mode: `config`
```config
set community { COMMUNITY-NUMBER | no-
advertise | no-export | no-export-subconfed }
```

### set default interface INTERFACE
- mode: `config-if`
```config
set default interface INTERFACE
no set default interface [INTERFACE]
```

### set interface INTERFACE
- mode: `config-if`
```config
set interface INTERFACE
no set interface [INTERFACE]
```

### set ip default next-hop NEXTHOP
- mode: `config`
```config
set ip default next-hop NEXTHOP
no set ip default next-hop [NEXTHOP]
```

### set ip next-hop { NEXTHOP | self }
- mode: `config`
```config
set ip next-hop { NEXTHOP | self }
no set ip next-hop
```

### set ipv6 default next-hop NEXTHOP
- mode: `config`
```config
set ipv6 default next-hop NEXTHOP
no set ipv6 default next-hop [NEXTHOP]
```

### set ipv6 next-hop NEXTHOP
- mode: `config`
```config
set ipv6 next-hop NEXTHOP
no set ipv6 next-hop [NEXTHOP]
```

### set local-preference LOCPREF
- mode: `config`
```config
set local-preference LOCPREF
no set local-preference [LOCPREF]
```

### set metric METRIC
- mode: `config`
```config
set metric METRIC
no set metric [METRIC]
```

### set metric-type { type-1 | type-2 | internal}
- mode: `config`
```config
set metric-type { type-1 | type-2 | internal}
no set metric-type { type-1 | type-2 | internal}
```

### set origin {igp | incomplete}
- mode: `config`
```config
set origin {igp | incomplete}
no set origin {igp | incomplete}
```

### set tag TAG
- mode: `config`
```config
set tag TAG
no set tag [TAG]
```

### show route-map [ROUTE-MAP-NAME]
- mode: `exec`
```config
show route-map [ROUTE-MAP-NAME]
```

### clear route-map [ROUTE-MAP-NAME]
- mode: `config`
```config
clear route-map [ROUTE-MAP-NAME]
```

