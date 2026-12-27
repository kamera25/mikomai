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
- 抽出コマンドテンプレート数: 2, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### command_1
- mode: `admin_config`
```config
ethernet filter num kind src_mac [dst_mac [offset byte_list]]
ethernet filter num kind type [scope] [offset byte_list]
no ethernet filter num [kind ...]
```

### show status ethernet filter type [scope]
- mode: `exec`
```config
show status ethernet filter type [scope]
```

