---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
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
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- acl
- furukawa_fitelnet
- access-list
- filter
- permit
- deny
- firewall
- furukawa
- fitelnet
- access
- control
- lists
- cmd
- refe
- config
- no
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# Furukawa Fitelnet Access Control Lists (ACL) (cmd refe config)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 15, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### no access-list <IPv4 標準アクセスリスト番号>
- mode: `config`
```config
no access-list <IPv4 標準アクセスリスト番号>
access-list <IPv4 標準アクセスリスト番号> { spi | permit | deny | permit-log | deny-log }{ any | <src-address> [<src-
```

### command_2
- mode: `config`
```config
access-list <IPv4 拡張アクセスリスト番号> {spi | permit | deny | permit-log | deny-log} {<protocol-number> | <protocol-
```

### command_3
- mode: `config`
```config
access-list <IPv4 拡張アクセスリスト番号> {spi | permit | deny| permit-log | deny-log} {<protocol-number> | <protocol-
```

### no access-list <IPv4 拡張アクセスリスト番号>
- mode: `config`
```config
no access-list <IPv4 拡張アクセスリスト番号>
```

### snmptrap, sunrpc, syslog,
- mode: `config`
```config
snmptrap, sunrpc, syslog,
```

### command_6
- mode: `config`
```config
access-list <IPv6 標準アクセスリスト番号 > {spi | permit | deny| permit-log | deny-log}{any | <src-prefix>}
no access-list <IPv6 標準アクセスリスト番号>
```

### command_7
- mode: `config`
```config
access-list <IPv6 拡張アクセスリスト番号 > {spi | permit | deny | permit-log | deny-log} {<nextheader-number> |
```

### no access-list <IPv6 拡張アクセスリスト番号>
- mode: `config`
```config
no access-list <IPv6 拡張アクセスリスト番号>
```

### dhcp (*4)
- mode: `config`
```config
dhcp (*4)
```

### command_10
- mode: `config`
```config
access-list <アクセスリスト番号> {permit | deny}{any | broadcast | multicast | <src_mac>} {any | broadcast | multicast |
```

### no access-list < アクセスリスト番号>
- mode: `config`
```config
no access-list < アクセスリスト番号>
```

### access-list < アクセスリスト番号> description < 説明>
- mode: `config`
```config
access-list < アクセスリスト番号> description < 説明>
no access-list < アクセスリスト番号> [description [<説明 >]]
```

### access-list log limit < ログ出力レート >
- mode: `config`
```config
access-list log limit < ログ出力レート >
no access-list log limit [ < ログ出力レート > ]
```

### ip access-list {standard | extended} < アクセスリスト名>
- mode: `config`
```config
ip access-list {standard | extended} < アクセスリスト名>
no ip access-list {standard | extended} < アクセスリスト名>
```

### snmp,snmptrap, sunrpc,
- mode: `config`
```config
snmp,snmptrap, sunrpc,
```

