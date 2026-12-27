---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: interfaces
category: configuration
command_type: configure
openconfig_paths:
- /interfaces/interface
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- interfaces
- furukawa_fitelnet
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- furukawa
- fitelnet
- addressing
- cmd
- refe
- ope
- show
- ip
parameters:
- name: ip_address
  type: ipv4
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: subnet_mask
  type: ipv4_mask
  required: true
  pattern: ^(?:\d{1,3}\.){3}\d{1,3}$
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# Furukawa Fitelnet Interfaces & IP Addressing (cmd refe ope)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `subnet_mask`: type=ipv4_mask, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show interface description
- mode: `exec`
```config
show interface description
```

### Interface Status Protocol Description
- mode: `config-if`
```config
Interface Status Protocol Description
```

### command_3
- mode: `exec`
```config
show interface gigaethernet [<インタフェース番号>[.<サブインタフェースインデックス番号>]] [extended-statistics]
```

### command_4
- mode: `config`
```config
IP address is {{ip_address}}/24 (Port-channel 111)
```

### VLAN is 111
- mode: `config`
```config
VLAN is 111
```

### command_6
- mode: `config`
```config
Encapsulation ARPA, Duplex half, speed 10Mb/s, media metal
```

### SNMP link-status trap: Enabled
- mode: `config`
```config
SNMP link-status trap: Enabled
```

### command_8
- mode: `config`
```config
IP address is {{ip_address}}/24 (Port-channel 301)
```

### VLAN is 301
- mode: `config`
```config
VLAN is 301
```

### command_10
- mode: `config`
```config
Encapsulation ARPA, Duplex full, speed 100Mb/s, media metal
```

### command_11
- mode: `exec`
```config
show interface port-channel [< インタフェース番号>] [detail]
```

### IP address is {{ip_address}}/24
- mode: `config`
```config
IP address is {{ip_address}}/24
```

### MTU is 1500 bytes
- mode: `config`
```config
MTU is 1500 bytes
```

### command_14
- mode: `config`
```config
Encapsulation ARPA, loopback not set, not point-to-point link
```

### SNMP link-status trap:Enabled
- mode: `config`
```config
SNMP link-status trap:Enabled
```

### MTU is 1500 bytes, MPLS MTU is 1500 bytes
- mode: `config`
```config
MTU is 1500 bytes, MPLS MTU is 1500 bytes
```

### show interface port-channel survey
- mode: `exec`
```config
show interface port-channel survey
```

### Interface Status Survey Since Description
- mode: `config-if`
```config
Interface Status Survey Since Description
```

### show interface loopback [< インタフェース番号 >]
- mode: `exec`
```config
show interface loopback [< インタフェース番号 >]
```

### IP address is {{ip_address}}/32
- mode: `config`
```config
IP address is {{ip_address}}/32
MTU is 33168 bytes
Encapsulation UNKNOWN
```

### show interface null [0]
- mode: `exec`
```config
show interface null [0]
```

### MTU is 65535 bytes
- mode: `config`
```config
MTU is 65535 bytes
Encapsulation ARPA, Duplex unknown, speed unknown
```

### show interface tunnel [< インタフェース番号>] [detail]
- mode: `exec`
```config
show interface tunnel [< インタフェース番号>] [detail]
```

### Tunnel 1 is up, line protocol is up
- mode: `config`
```config
Tunnel 1 is up, line protocol is up
```

### Encapsulation ESP, point-to-point link
- mode: `config`
```config
Encapsulation ESP, point-to-point link
```

### Encapsulation IPinIP
- mode: `config`
```config
Encapsulation IPinIP
```

### Encapsulation EtherIP, point-to-point link
- mode: `config`
```config
Encapsulation EtherIP, point-to-point link
```

### tunnel source address xxx.xxx.xxx.xxx
- mode: `config`
```config
tunnel source address xxx.xxx.xxx.xxx
tunnel destination address xxx.xxx.xxx.xxx
```

### Tunnel 101 is up, line protocol is up
- mode: `config`
```config
Tunnel 101 is up, line protocol is up
```

### Encapsulation PPP/L2TPv2, point-to-point link
- mode: `config`
```config
Encapsulation PPP/L2TPv2, point-to-point link
```

### Tunnel 1 is up, line protocol is down
- mode: `config`
```config
Tunnel 1 is up, line protocol is down
```

### Encapsulation PPP, point-to-point link
- mode: `config`
```config
Encapsulation PPP, point-to-point link
```

### tunnel destination address
- mode: `config`
```config
tunnel destination address
```

### show interface tunnel survey
- mode: `exec`
```config
show interface tunnel survey
```

### command_35
- mode: `exec`
```config
show interface lte-module [< インタフェース番号>] [verbose]
```

### Encapsulation ARPA
- mode: `config`
```config
Encapsulation ARPA
```

### command_37
- mode: `exec`
```config
show interface trunk-channel [< インタフェース番号 >[.< サブインタフェースインデックス番号 >]] [extended-
```

### IP address is {{ip_address}}/24 (Port-channel 1)
- mode: `config`
```config
IP address is {{ip_address}}/24 (Port-channel 1)
```

### VLAN is 100
- mode: `config`
```config
VLAN is 100
VLAN-Tag terminate
Encapsulation ARPA, Duplex full, speed 1000Mb/s
```

### show interface usb-ethernet [< インタフェース番号>]
- mode: `exec`
```config
show interface usb-ethernet [< インタフェース番号>]
```

### command_41
- mode: `config`
```config
IP address is {{ip_address}}/24 (Port-channel 101)
```

### show ip fragments statistics
- mode: `exec`
```config
show ip fragments statistics
```

### show vlan-id-any status
- mode: `exec`
```config
show vlan-id-any status
```

### Interface Valid vlan-id
- mode: `config-if`
```config
Interface Valid vlan-id
```

### show tag-map [summary | tunnel < インタフェース番号> ]
- mode: `exec`
```config
show tag-map [summary | tunnel < インタフェース番号> ]
```

### tunnel < インタフェー
- mode: `config`
```config
tunnel < インタフェー
```

### Interface entries
- mode: `config-if`
```config
Interface entries
Tunnel 1 2
```

### Tunnel 11111111 1
- mode: `config`
```config
Tunnel 11111111 1
```

### show pppoe session [tunnel < インタフェース番号>]
- mode: `exec`
```config
show pppoe session [tunnel < インタフェース番号>]
```

### Interface Tunnel 1
- mode: `config-if`
```config
Interface Tunnel 1
```

### show pppoe session summary
- mode: `exec`
```config
show pppoe session summary
```

### command_52
- mode: `config`
```config
dhcp server [< インタフェース名> [< インタフェース番号>]] {enable|disable} [moff]
```

### command_53
- mode: `config`
```config
dhcp relay [< インタフェース名> [< インタフェース番号 >]] {enable|disable} [moff]
```

### command_54
- mode: `exec`
```config
show ip arp [vrf <VRF名>] [< インタフェース名> < インタフェース番号 >] [<IPv4 アドレス > | <MACアドレス > |
```

### command_55
- mode: `exec`
```config
show ip community-list [{< コミュニティリスト番号 > | < コミュニティリスト名 >}]
```

### command_56
- mode: `exec`
```config
show ip extcommunity-list [{<拡張コミュニティリスト番号>|< 拡張コミュニティリスト名 >}]
```

### permit RT:xxxxx:xxxxx
- mode: `config`
```config
permit RT:xxxxx:xxxxx
```

### show ip icmp status [vrf <VRF名 > | all]
- mode: `exec`
```config
show ip icmp status [vrf <VRF名 > | all]
```

### show ip interface brief
- mode: `exec`
```config
show ip interface brief
```

### command_60
- mode: `config-if`
```config
Interface IP-Address Port-Channel Status Protocol
```

### command_61
- mode: `exec`
```config
show ip interface gigaethernet [< インタフェース番号 >[.< サブインタフェースインデックス番号>]]
```

### command_62
- mode: `config`
```config
IP address is xxx.xxx.xxx.xxx, subnet mask is xxx.xxx.xxx.xxx
```

### show ip interface port-channel [< インタフェース番号>]
- mode: `exec`
```config
show ip interface port-channel [< インタフェース番号>]
```

### show ip interface loopback [< インタフェース番号>]
- mode: `exec`
```config
show ip interface loopback [< インタフェース番号>]
```

### command_65
- mode: `config`
```config
IP address is xxx.xxx.xxx.xxx, subnet mask is {{subnet_mask}}
MTU is 33168 bytes
```

### show ip interface null [0]
- mode: `exec`
```config
show ip interface null [0]
```

### command_67
- mode: `config`
```config
IP address is unassigned, subnet mask is unassigned
```

### show ip interface tunnel [< インタフェース番号 >]
- mode: `exec`
```config
show ip interface tunnel [< インタフェース番号 >]
```

### show ip interface lte-module [< インタフェース番号>]
- mode: `exec`
```config
show ip interface lte-module [< インタフェース番号>]
```

### command_70
- mode: `exec`
```config
show ip interface trunk-channel [< インタフェース番号 >[.< サブインタフェースインデックス番号>]]
```

### show ip local pool [< アドレスプール名>]
- mode: `exec`
```config
show ip local pool [< アドレスプール名>]
```

### command_72
- mode: `exec`
```config
show ip prefix-list [< プロトコル名 >] [< プレフィックスリスト名> [< プレフィックス > [first-match | longer] | seq <
```

### OSPF Prefix-List
- mode: `config`
```config
OSPF Prefix-List
```

### BGP Prefix-List
- mode: `config`
```config
BGP Prefix-List
```

### command_75
- mode: `exec`
```config
show ip prefix-list [< プロトコル名>] detail [< プレフィックスリスト名>]
```

### command_76
- mode: `config`
```config
Prefix-list with the last deletion/insertion: prefix-list-A
```

### Prefix-list with the last deletion/insertion
- mode: `config`
```config
Prefix-list with the last deletion/insertion
```

### command_78
- mode: `exec`
```config
show ip prefix-list [< プロトコル名 >] summary [< プレフィックスリスト名>]
```

### command_79
- mode: `exec`
```config
show ip protocols [rip | ospf [all | < プロセス番号 >] | bgp]
```

### ospf [all | < プロセス番号
- mode: `config`
```config
ospf [all | < プロセス番号
```

