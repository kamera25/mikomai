---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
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
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- interfaces
- yamaha
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- rtx
- addressing
- cmdref
- line
- isdn
- pp
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# Yamaha RTX Interfaces & IP Addressing (cmdref)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### line type interface line [channels]
- mode: `admin_config`
```config
line type interface line [channels]
no line type interface line [channels]
```

### command_2
- mode: `admin_config`
```config
isdn local address interface isdn_num[/sub_address]
isdn local address interface [/sub_address]
no isdn local address interface
```

### isdn terminator interface terminator
- mode: `admin_config`
```config
isdn terminator interface terminator
no isdn terminator interface [terminator]
```

### pp bind interface [interface]
- mode: `admin_config`
```config
pp bind interface [interface]
no pp bind [interface]
```

### account threshold [interface] yen
- mode: `admin_config`
```config
account threshold [interface] yen
account threshold pp yen
no account threshold interface [yen]
no account threshold [yen]
no account threshold pp [yen]
```

### leased backup peer_num
- mode: `admin_config`
```config
leased backup peer_num
no leased backup [peer_num]
```

### pp always-on switch [time]
- mode: `admin_config`
```config
pp always-on switch [time]
no pp always-on
```

### command_8
- mode: `admin_config`
```config
isdn remote address call_arrive isdn_num [/sub_address] [isdn_num_list]
isdn remote address call_arrive isdn_num [isdn_num_list]
no isdn remote address call_arrive [isdn_num [/sub_address] [isdn_num_list]]
```

### isdn auto connect auto
- mode: `admin_config`
```config
isdn auto connect auto
no isdn auto connect [auto]
```

### isdn remote call order order
- mode: `admin_config`
```config
isdn remote call order order
no isdn remote call order [order]
```

### command_11
- mode: `admin_config`
```config
isdn arrive permit arrive [vrrp interface vrid[slave]]
no isdn arrive permit [arrive]
```

### isdn call permit permit
- mode: `admin_config`
```config
isdn call permit permit
no isdn call permit [permit]
```

### isdn call block time time
- mode: `admin_config`
```config
isdn call block time time
no isdn call block time [time]
```

### isdn call prohibit time time
- mode: `admin_config`
```config
isdn call prohibit time time
no isdn call prohibit time [time]
```

### isdn callback request callback_request
- mode: `admin_config`
```config
isdn callback request callback_request
no isdn callback request [callback_request]
```

### isdn callback permit callback_permit
- mode: `admin_config`
```config
isdn callback permit callback_permit
no isdn callback permit [callback_permit]
```

### isdn callback request type type
- mode: `admin_config`
```config
isdn callback request type type
no isdn callback request type [type]
```

### isdn callback permit type type1 [type2]
- mode: `admin_config`
```config
isdn callback permit type type1 [type2]
no isdn callback permit type [type1 [type2]]
```

### isdn callback mscbcp user-specify specify
- mode: `admin_config`
```config
isdn callback mscbcp user-specify specify
```

### isdn callback response time type time
- mode: `admin_config`
```config
isdn callback response time type time
no isdn callback response time [type]
```

### isdn callback wait time time
- mode: `admin_config`
```config
isdn callback wait time time
no isdn callback wait time [time]
```

### isdn disconnect policy type
- mode: `admin_config`
```config
isdn disconnect policy type
no isdn disconnect policy [type]
```

### isdn disconnect time time
- mode: `admin_config`
```config
isdn disconnect time time
no isdn disconnect time [time]
```

### isdn fast disconnect time time
- mode: `admin_config`
```config
isdn fast disconnect time time
no no isdn fast disconnect time [time]
```

### isdn forced disconnect time time
- mode: `admin_config`
```config
isdn forced disconnect time time
no isdn forced disconnect time [time]
```

### isdn disconnect input time time
- mode: `admin_config`
```config
isdn disconnect input time time
no isdn disconnect input time [time]
```

### isdn disconnect output time time
- mode: `admin_config`
```config
isdn disconnect output time time
no isdn disconnect output time [time]
```

### isdn disconnect interval time unit watch spare
- mode: `admin_config`
```config
isdn disconnect interval time unit watch spare
no isdn disconnect interval time [unit watch spare]
```

### line type interface line
- mode: `admin_config`
```config
line type interface line
no line type interface line
```

### command_30
- mode: `admin_config`
```config
pri leased channel pri/info timeslot_head timeslot_num
no pri leased channel pri/info [timeslot_head timeslot_num]
```

### pp bind interface[/info] [interface[/info]]
- mode: `admin_config`
```config
pp bind interface[/info] [interface[/info]]
no pp bind [interface/info]
```

### ip routing routing
- mode: `admin_config`
```config
ip routing routing
no ip routing [routing]
```

### command_33
- mode: `admin_config`
```config
ip interface address ip_address/mask [broadcast broadcast_ip]
ip interface address dhcp
ip wan address dhcp
ip pp address ip_address[/mask]
ip loopback address ip_address[/mask]
ip bridge_interface address ip_address/mask [broadcast broadcast_ip]
```

### ip interface secondary address ip_address[/mask]
- mode: `admin_config`
```config
ip interface secondary address ip_address[/mask]
ip interface secondary address dhcp
no ip interface secondary address [ip_address/mask]
```

### ip interface mtu mtu0
- mode: `admin_config`
```config
ip interface mtu mtu0
ip pp mtu mtu1
ip tunnel mtu mtu2
no ip interface mtu [mtu0]
no ip pp mtu [mtu1]
no ip tunnel mtu [mtu2]
```

### ip interface rebound switch
- mode: `admin_config`
```config
ip interface rebound switch
ip pp rebound switch
ip tunnel rebound switch
no ip interface rebound [switch]
no ip pp rebound [switch]
no ip tunnel rebound [switch]
```

### ip simple-service service
- mode: `admin_config`
```config
ip simple-service service
no ip simple-service [service]
```

### command_38
- mode: `admin_config`
```config
ip route network gateway gateway1 [parameter] [gateway gateway2 [parameter]...]
no ip route network [gateway...]
```

### ip interface dhcp auto default-route-add switch
- mode: `admin_config`
```config
ip interface dhcp auto default-route-add switch
no ip interface dhcp auto default-route-add [switch]
```

### command_40
- mode: `admin_config`
```config
ip interface dhcp auto interface-route-add switch
no ip interface dhcp auto interface-route-add [switch]
```

### command_41
- mode: `admin_config`
```config
ip filter filter_num pass_reject src_addr[/mask] [dest_addr[/mask] [protocol [src_port_list [dest_port_list]]]]
no ip filter filter_num [pass_reject]
```

### command_42
- mode: `admin_config`
```config
ip filter set name direction filter_list [filter_list ...]
no ip filter set name [direction ...]
```

### ip filter source-route filter_out
- mode: `admin_config`
```config
ip filter source-route filter_out
no ip filter source-route [filter_out]
```

### ip filter directed-broadcast filter_out
- mode: `admin_config`
```config
ip filter directed-broadcast filter_out
ip filter directed-broadcast filter filter_num [filter_num ...]
no ip filter directed-broadcast
```

### command_45
- mode: `admin_config`
```config
ip filter dynamic dyn_filter_num srcaddr[/mask] dstaddr[/mask] protocol [option ...]
ip filter dynamic dyn_filter_num srcaddr[/mask] dstaddr[/mask] filter filter_list [in filter_list] [out filter_list] [option...]
no ip filter dynamic dyn_filter_num
```

### command_46
- mode: `admin_config`
```config
ip filter dynamic timer option=timeout [option=timeout...]
no ip filter dynamic timer
```

### ip filter fqdn timer time [auto=switch]
- mode: `admin_config`
```config
ip filter fqdn timer time [auto=switch]
no ip filter fqdn timer [time]
```

### command_48
- mode: `admin_config`
```config
ip interface intrusion detection direction [type] switch [option]
ip pp intrusion detection direction [type] switch [option]
ip tunnel intrusion detection direction [type] switch [option]
no ip interface intrusion detection direction [type] switch [option]
no ip pp intrusion detection direction [type] switch [option]
no ip tunnel intrusion detection direction [type] switch [option]
```

### command_49
- mode: `admin_config`
```config
ip interface intrusion detection notice-interval frequency
ip pp intrusion detection notice-interval frequency
ip tunnel intrusion detection notice-interval frequency
no ip interface intrusion detection notice-interval
no ip pp intrusion detection notice-interval
no ip tunnel intrusion detection notice-interval
```

### command_50
- mode: `admin_config`
```config
ip interface intrusion detection repeat-control time
ip pp intrusion detection repeat-control time
ip tunnel intrusion detection repeat-control time
no ip interface intrusion detection repeat-control
no ip pp intrusion detection repeat-control
no ip tunnel intrusion detection repeat-control
```

### ip interface intrusion detection report num
- mode: `admin_config`
```config
ip interface intrusion detection report num
ip pp intrusion detection report num
```

### ip interface tcp mss limit mss
- mode: `admin_config`
```config
ip interface tcp mss limit mss
ip pp tcp mss limit mss
ip tunnel tcp mss limit mss
no ip interface tcp mss limit [mss]
no ip pp tcp mss limit [mss]
no ip tunnel tcp mss limit [mss]
```

### ip interface tcp window-scale sw
- mode: `admin_config`
```config
ip interface tcp window-scale sw
ip pp tcp window-scale sw
ip tunnel tcp window-scale sw
no ip interface tcp window-scale [...]
no ip pp tcp window-scale [...]
no ip tunnel tcp window-scale [...]
```

### tcp session limit limit
- mode: `admin_config`
```config
tcp session limit limit
no tcp session limit [limit]
```

### ip route change log log
- mode: `admin_config`
```config
ip route change log log
no ip route change log [log]
```

### command_56
- mode: `admin_config`
```config
ip interface secure filter direction [filter_list...] [dynamic filter_list...]
ip pp secure filter direction [filter_list...] [dynamic filter_list...]
ip tunnel secure filter direction [filter_list...] [dynamic filter_list...]
ip interface secure filter name set_name
ip pp secure filter name set_name
ip tunnel secure filter name set_name
```

### ip fragment remove df-bit rule
- mode: `admin_config`
```config
ip fragment remove df-bit rule
no ip fragment remove df-bit [rule]
```

### command_58
- mode: `admin_config`
```config
ip tos supersede id tos [precedence=precedence] filter_num [filter_num_list]
no ip tos supersede id [tos]
```

### ip interface proxyarp proxyarp
- mode: `admin_config`
```config
ip interface proxyarp proxyarp
ip interface proxyarp vrrp vrid
no ip interface proxyarp [proxyarp]
```

### ip arp timer timer [retry]
- mode: `admin_config`
```config
ip arp timer timer [retry]
no ip arp timer [timer [retry]]
```

### command_61
- mode: `admin_config`
```config
ip interface arp static ip_address mac_address [mtu=mtu]
no ip interface arp static ip_address[...]
```

### ip interface arp queue length len
- mode: `admin_config`
```config
ip interface arp queue length len
no ip interface arp queue length [len]
```

### ip interface arp log switch
- mode: `admin_config`
```config
ip interface arp log switch
no ip interface arp log [switch]
```

### ip implicit-route preference preference
- mode: `admin_config`
```config
ip implicit-route preference preference
no ip implicit-route preference [preference]
```

### ip flow timer protocol time
- mode: `admin_config`
```config
ip flow timer protocol time
no ip flow timer protocol [time]
```

### ip flow limit limit
- mode: `admin_config`
```config
ip flow limit limit
no ip flow limit [limit]
```

### ip reassembly hold-time time
- mode: `admin_config`
```config
ip reassembly hold-time time
no ip reassembly hold-time [time]
```

### command_68
- mode: `admin_config`
```config
ip dscp supersede id dscp filter_num [filter_num_list]
no ip dscp supersede id [dscp]
```

### ip pp remote address ip_address
- mode: `admin_config`
```config
ip pp remote address ip_address
ip pp remote address dhcpc [interface]
no ip pp remote address [ip_address]
```

### command_70
- mode: `admin_config`
```config
ip pp remote address pool ip_address [ip_address...]
ip pp remote address pool ip_address-ip_address
ip pp remote address pool dhcp [interface [type]]
ip pp remote address pool dhcp scope [socpe_num]
ip pp remote address pool dhcpc [interface]
no ip pp remote address pool
```

### command_71
- mode: `admin_config`
```config
pp keepalive interval interval [retry-interval=retry-interval] [count=count] [time=time]
no pp keepalive interval [interval [count]]
```

### pp keepalive use lcp-echo
- mode: `admin_config`
```config
pp keepalive use lcp-echo
pp keepalive use icmp-echo dest_ip [option=value...] [dest_ip [option=value...]...]
pp keepalive use lcp-echo icmp-echo dest_ip [option=value...] [dest_ip [option=value...]...]
pp keepalive use off
no pp keepalive use
```

### pp keepalive log log
- mode: `admin_config`
```config
pp keepalive log log
no pp keepalive log [log]
```

### leased keepalive down action
- mode: `admin_config`
```config
leased keepalive down action
no leased keepalive down [action]
```

### rip use use
- mode: `admin_config`
```config
rip use use
no rip use [use]
```

### command_76
- mode: `admin_config`
```config
ip interface rip trust gateway [except] gateway [gateway...]
ip pp rip trust gateway [except] gateway [gateway...]
ip tunnel rip trust gateway [except] gateway [gateway...]
no ip interface rip trust gateway [[except] gateway [gateway...]]
no ip pp rip trust gateway [[except] gateway [gateway...]]
no ip tunnel rip trust gateway [[except] gateway [gateway...]]
```

### command_77
- mode: `admin_config`
```config
rip preference preference [invalid-route-reactivate=switch]
no rip preference [preference [invalid-route-reactivate=switch]]
```

### command_78
- mode: `admin_config`
```config
ip interface rip send send [version version [broadcast]]
ip pp rip send send [version version [broadcast]]
ip tunnel rip send send [version version [broadcast]]
no ip interface rip send [send...]
no ip pp rip send [send...]
no ip tunnel rip send [send...]
```

### command_79
- mode: `admin_config`
```config
ip interface rip receive receive [version version [version]]
ip pp rip receive receive [version version [version]]
ip tunnel rip receive receive [version version [version]]
no ip interface rip receive [receive...]
no ip pp rip receive [receive...]
no ip tunnel rip receive [receive...]
```

### ip interface rip filter direction filter_list
- mode: `admin_config`
```config
ip interface rip filter direction filter_list
ip pp rip filter direction filter_list
ip tunnel rip filter direction filter_list
no ip interface rip filter direction [filter_list]
no ip pp rip filter direction filter_list
no ip tunnel rip filter direction filter_list
```

