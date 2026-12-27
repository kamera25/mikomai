---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: acl-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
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
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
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
- ope
- show
parameters:
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_2
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_3
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: subnet_mask
  type: ipv4_mask
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: ip_address_4
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: acl | Mode: repo]
[OpenConfig: /acl]
[ParentIndex: openconfig/acl/INDEX.md]

# Furukawa Fitelnet Access Control Lists (ACL) (cmd refe ope)

## 共通概念
- OpenConfig領域: Access Control Lists (ACL) (/acl)
- 抽出コマンドテンプレート数: 75, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_2`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_3`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `subnet_mask`: type=ipv4_mask, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_4`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### command_1
- mode: `exec`
```config
show access-lists [ { < アクセスリスト番号> | < アクセスリスト名 > } ]
```

### access-list 100
- mode: `config`
```config
access-list 100
description :
permit ip {{ip_address}} {{ip_address_2}} any
deny udp any {{ip_address_3}} {{subnet_mask}}
access-list 101
description : Accept TCP
permit tcp any range [100, 200] any eq [100]
```

### command_3
- mode: `exec`
```config
show access-lists statistics [ < インタフェース名 > [ { in | out } [ { < アクセスリスト番号 > | < アクセスリスト名 > } ] ] ]
```

### deny udp any {{ip_address}} {{subnet_mask}}
- mode: `config`
```config
deny udp any {{ip_address}} {{subnet_mask}}
```

### access-list 101
- mode: `config`
```config
access-list 101
description : Accept TCP
permit tcp any range [100, 200] any eq [100]
```

### permit udp any {{ip_address}} {{subnet_mask}}
- mode: `config`
```config
permit udp any {{ip_address}} {{subnet_mask}}
```

### vlan-id 11 output
- mode: `config`
```config
vlan-id 11 output
access-list 120
description :
permit ip {{ip_address}} {{ip_address_2}} any
```

### deny udp(17) any {{ip_address}} {{subnet_mask}}
- mode: `config`
```config
deny udp(17) any {{ip_address}} {{subnet_mask}}
```

### command_9
- mode: `exec`
```config
show access-lists statistics spi [< インタフェース名 > [< インタフェース番号>]] [detail]
```

### command_10
- mode: `config`
```config
permit tcp(6) {{ip_address}} {{subnet_mask}} eq [50001] {{ip_address_2}} {{subnet_mask}} eq [15000]
```

### command_11
- mode: `config`
```config
permit icmp(1) {{ip_address}} {{subnet_mask}} {{ip_address_2}} {{subnet_mask}} echo-reply (0) id 12345 seq 0
```

### show access-lists statistics spi summary
- mode: `exec`
```config
show access-lists statistics spi summary
```

### show access-lists statistics to-host [detail]
- mode: `exec`
```config
show access-lists statistics to-host [detail]
```

### IPv6 ND 0
- mode: `config`
```config
IPv6 ND 0
IPv6 OSPF 0
```

### IPv6 DHCP 0
- mode: `config`
```config
IPv6 DHCP 0
```

### permit tcp(6) any eq bgp(179) any
- mode: `config`
```config
permit tcp(6) any eq bgp(179) any
```

### permit tcp(6) any any eq bgp(179)
- mode: `config`
```config
permit tcp(6) any any eq bgp(179)
```

### permit udp(17) any eq domain(53) any
- mode: `config`
```config
permit udp(17) any eq domain(53) any
```

### permit udp(17) any any eq domain(53)
- mode: `config`
```config
permit udp(17) any any eq domain(53)
```

### permit tcp(6) any eq domain(53) any
- mode: `config`
```config
permit tcp(6) any eq domain(53) any
```

### permit tcp(6) any any eq domain(53)
- mode: `config`
```config
permit tcp(6) any any eq domain(53)
```

### command_22
- mode: `config`
```config
permit tcp(6) any range [ftp-data(20), ftp(21)] any
```

### command_23
- mode: `config`
```config
permit tcp(6) any any range [ftp-data(20), ftp(21)]
```

### permit udp(17) any any eq isakmp(500)
- mode: `config`
```config
permit udp(17) any any eq isakmp(500)
```

### permit udp(17) any any eq [4500]
- mode: `config`
```config
permit udp(17) any any eq [4500]
```

### permit udp(17) any eq ntp(123) any
- mode: `config`
```config
permit udp(17) any eq ntp(123) any
```

### permit tcp(6) any eq [123] any
- mode: `config`
```config
permit tcp(6) any eq [123] any
```

### permit udp(17) any any eq snmp(161)
- mode: `config`
```config
permit udp(17) any any eq snmp(161)
```

### permit udp(17) any eq tacacs(49) any
- mode: `config`
```config
permit udp(17) any eq tacacs(49) any
```

### permit tcp(6) any eq tacacs(49) any
- mode: `config`
```config
permit tcp(6) any eq tacacs(49) any
```

### permit tcp(6) any eq telnet(23) any
- mode: `config`
```config
permit tcp(6) any eq telnet(23) any
```

### permit tcp(6) any any eq telnet(23)
- mode: `config`
```config
permit tcp(6) any any eq telnet(23)
```

### permit [112] any {{ip_address}} {{subnet_mask}}
- mode: `config`
```config
permit [112] any {{ip_address}} {{subnet_mask}}
```

### permit tcp(6) any eq [2379] any
- mode: `config`
```config
permit tcp(6) any eq [2379] any
```

### permit tcp(6) any any eq [2379]
- mode: `config`
```config
permit tcp(6) any any eq [2379]
```

### permit udp(17) any any eq [1701]
- mode: `config`
```config
permit udp(17) any any eq [1701]
```

### permit ospf(89) any any
- mode: `config`
```config
permit ospf(89) any any
```

### permit [115] any any
- mode: `config`
```config
permit [115] any any
```

### permit icmp(1) any any survey/sla
- mode: `config`
```config
permit icmp(1) any any survey/sla
```

### permit tcp(6) any eq [22] any
- mode: `config`
```config
permit tcp(6) any eq [22] any
```

### permit tcp(6) any any eq [22]
- mode: `config`
```config
permit tcp(6) any any eq [22]
```

### permit udp(17) any any eq bootpc(68)
- mode: `config`
```config
permit udp(17) any any eq bootpc(68)
```

### permit udp(17) any any eq bootps(67)
- mode: `config`
```config
permit udp(17) any any eq bootps(67)
```

### permit icmp(1) any any
- mode: `config`
```config
permit icmp(1) any any
```

### permit udp(17) any eq [1812] any
- mode: `config`
```config
permit udp(17) any eq [1812] any
```

### permit udp(17) any eq [1813] any
- mode: `config`
```config
permit udp(17) any eq [1813] any
```

### permit udp(17) any any eq [5060]
- mode: `config`
```config
permit udp(17) any any eq [5060]
```

### permit udp(17) any any eq [5070]
- mode: `config`
```config
permit udp(17) any any eq [5070]
```

### permit tcp(6) any any eq [5060]
- mode: `config`
```config
permit tcp(6) any any eq [5060]
```

### permit tcp(6) any any eq [5070]
- mode: `config`
```config
permit tcp(6) any any eq [5070]
```

### permit udp(17) any any eq rip(520)
- mode: `config`
```config
permit udp(17) any any eq rip(520)
```

### permit igmp(2) any any
- mode: `config`
```config
permit igmp(2) any any
```

### permit udp(17) any any eq [862]
- mode: `config`
```config
permit udp(17) any any eq [862]
```

### permit tcp(6) any any eq [862]
- mode: `config`
```config
permit tcp(6) any any eq [862]
```

### permit tcp(6) any any eq [50443]
- mode: `config`
```config
permit tcp(6) any any eq [50443]
```

### permit [112] any ff02::12/128
- mode: `config`
```config
permit [112] any ff02::12/128
```

### IPv6 ND
- mode: `config`
```config
IPv6 ND
permit icmp6(58) any any neighbor-solicitation (135)
```

### command_58
- mode: `config`
```config
permit icmp6(58) any any neighbor-advertisement (136)
```

### IPv6 OSPF
- mode: `config`
```config
IPv6 OSPF
permit [89] any any
```

### permit icmp6(58) any any survey/sla
- mode: `config`
```config
permit icmp6(58) any any survey/sla
```

### IPv6 DHCP
- mode: `config`
```config
IPv6 DHCP
permit udp(17) any any eq [546]
```

### permit udp(17) any any eq [547]
- mode: `config`
```config
permit udp(17) any any eq [547]
```

### permit icmp6(58) any any
- mode: `config`
```config
permit icmp6(58) any any
```

### show access-lists log statistics
- mode: `exec`
```config
show access-lists log statistics
```

### Access-list log limit 60
- mode: `config`
```config
Access-list log limit 60
```

### show access-lists statistics lan out
- mode: `exec`
```config
show access-lists statistics lan out
```

### command_67
- mode: `exec`
```config
show access-lists statistics lan out [ { < アクセスリスト番号> | < アクセスリスト名> } ]
```

### show access-lists dynamic
- mode: `exec`
```config
show access-lists dynamic
```

### command_69
- mode: `exec`
```config
show ext-base filter <allowlist番号 > { summary | allowlist [ mac | ip | failed ]}
```

### IP address : {{ip_address}}
- mode: `config`
```config
IP address : {{ip_address}}
IP address : {{ip_address_2}}
IP address : {{ip_address_3}}
IP address : {{ip_address_4}}
```

### show fqdn-list [fqdn-list番号]
- mode: `exec`
```config
show fqdn-list [fqdn-list番号]
```

### IPv6 Address
- mode: `config`
```config
IPv6 Address
```

### command_73
- mode: `exec`
```config
show macfilter interface [< インタフェース名> {< インタフェース番号>|vlan-id {<VLAN-ID値>|any}} [MAC アドレス ]]
```

### command_74
- mode: `exec`
```config
show macfilter statistics [< インタフェース名> {< インタフェース番号>|vlan-id {<VLAN-ID値>|any}} [MACアドレス ]]
```

### show radius-group [<認証グループ名>]
- mode: `exec`
```config
show radius-group [<認証グループ名>]
```

