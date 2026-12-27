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
- pp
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

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# Yamaha RTX Interfaces & IP Addressing (cmdref)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 78, 制約ルール数: 0

## パラメータ制約
- `ip_address`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_2`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_3`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `ip_address_4`: type=ipv4, required, pattern=`^(?:\d{1,3}\.){3}\d{1,3}$`
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### pp bind interface [interface]
- mode: `admin_config`
```config
pp bind interface [interface]
no pp bind [interface]
```

### pp always-on switch [time]
- mode: `admin_config`
```config
pp always-on switch [time]
no pp always-on
```

### pp select 1
- mode: `admin_config`
```config
pp select 1
pp bind pri1/1
```

### pp bind interface[/info] [interface[/info]]
- mode: `admin_config`
```config
pp bind interface[/info] [interface[/info]]
no pp bind [interface/info]
```

### command_5
- mode: `admin_config`
```config
ip route network gateway gateway1 [parameter] [gateway gateway2 [parameter]...]
no ip route network [gateway...]
```

### interface
- mode: `admin_config`
```config
interface
```

### command_7
- mode: `admin_config`
```config
ip filter filter_num pass_reject src_addr[/mask] [dest_addr[/mask] [protocol [src_port_list [dest_port_list]]]]
no ip filter filter_num [pass_reject]
```

### ntp 123
- mode: `admin_config`
```config
ntp 123
```

### snmp 161
- mode: `admin_config`
```config
snmp 161
syslog 514
```

### command_10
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

### command_13
- mode: `admin_config`
```config
ip filter dynamic dyn_filter_num srcaddr[/mask] dstaddr[/mask] protocol [option ...]
ip filter dynamic dyn_filter_num srcaddr[/mask] dstaddr[/mask] filter filter_list [in filter_list] [out filter_list] [option...]
no ip filter dynamic dyn_filter_num
```

### command_14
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

### ip route change log log
- mode: `admin_config`
```config
ip route change log log
no ip route change log [log]
```

### ip lan1 address {{ip_address}}/24
- mode: `admin_config`
```config
ip lan1 address {{ip_address}}/24
ip lan2 address {{ip_address_2}}/24
```

### ip lan1 rip send on version 2
- mode: `admin_config`
```config
ip lan1 rip send on version 2
ip lan1 rip receive on version 2
ip filter 1 reject {{ip_address}}/24
ip filter 100 pass *
ip lan1 rip filter out 1 100
ip lan1 rip force-to-advertise {{ip_address_2}}/30
ip lan1 rip force-to-advertise {{ip_address_3}}/32
ip lan1 rip force-to-advertise {{ip_address_4}}/32
```

### command_19
- mode: `admin_config`
```config
ip keepalive num kind interval count gateway [gateway ...] [option=value ...]
no ip keepalive num
```

### show ip traffic list [interface]
- mode: `exec`
```config
show ip traffic list [interface]
show ip traffic list pp [peer_num]
show ip traffic list tunnel [tunnel_num]
```

### command_21
- mode: `admin_config`
```config
ip forward filter id order gateway gateway filter filter_id ... [keepalive keepalive_id ]
no ip forward filter id order [gateway gateway [filter filter_id ...] [keepalive keepalive_id] ]
```

### tunnel tunnel_num pp peer_num • [初期値] : -
- mode: `admin_config`
```config
tunnel tunnel_num pp peer_num • [初期値] : -
```

### command_23
- mode: `admin_config`
```config
pp auth username username password [myname myname mypass] [isdn1] [clid [isdn2...]] [mscbcp] [ip_address]
```

### command_24
- mode: `admin_config`
```config
pp auth username username password [myname myname mypass] [ip_address] [ip6_prefix]
no pp auth username username [password...]
```

### pp auth accept accept [accept]
- mode: `admin_config`
```config
pp auth accept accept [accept]
no pp auth accept [accept]
```

### pp auth request auth [arrive-only]
- mode: `admin_config`
```config
pp auth request auth [arrive-only]
no pp auth request [auth[arrive-only]]
```

### pp auth myname myname password
- mode: `admin_config`
```config
pp auth myname myname password
no pp auth myname [myname password]
```

### pp auth multi connect prohibit prohibit
- mode: `admin_config`
```config
pp auth multi connect prohibit prohibit
no pp auth multi connect prohibit [prohibit]
```

### tunnel enable tunnel_num [tunnel_num ...]
- mode: `admin_config`
```config
tunnel enable tunnel_num [tunnel_num ...]
no tunnel enable tunnel_num
```

### tunnel disable tunnel_num
- mode: `admin_config`
```config
tunnel disable tunnel_num
```

### tunnel type type [role]
- mode: `admin_config`
```config
tunnel type type [role]
no tunnel type [type [role]]
```

### tunnel encapsulation type
- mode: `admin_config`
```config
tunnel encapsulation type
no tunnel encapsulation
```

### tunnel endpoint remote address remote
- mode: `admin_config`
```config
tunnel endpoint remote address remote
no tunnel endpoint remote address [remote]
```

### tunnel endpoint local address local
- mode: `admin_config`
```config
tunnel endpoint local address local
no tunnel endpoint local address [local]
```

### tunnel endpoint address [local] remote
- mode: `admin_config`
```config
tunnel endpoint address [local] remote
no tunnel endpoint address [[local] remote]
```

### command_36
- mode: `admin_config`
```config
tunnel endpoint name [local_name] remote_name [type]
no tunnel endpoint name [local_name remote_name type]
```

### tunnel multipoint server id ip_address
- mode: `admin_config`
```config
tunnel multipoint server id ip_address
no tunnel multipoint server id [ip_address]
```

### tunnel multipoint local name name
- mode: `admin_config`
```config
tunnel multipoint local name name
no tunnel multipoint local name [name]
```

### tunnel multipoint limit limit
- mode: `admin_config`
```config
tunnel multipoint limit limit
no tunnel multipoint limit [limit]
```

### tunnel map-e type type
- mode: `admin_config`
```config
tunnel map-e type type
no tunnel map-e type [type]
```

### tunnel translation type
- mode: `admin_config`
```config
tunnel translation type
no tunnel translation [type]
```

### tunnel hb46pp auth myname myname password
- mode: `admin_config`
```config
tunnel hb46pp auth myname myname password
no tunnel hb46pp auth myname [myname password]
```

### tunnel hb46pp server server
- mode: `admin_config`
```config
tunnel hb46pp server server
no tunnel hb46pp server [server]
```

### tunnel ngn disconnect time time
- mode: `admin_config`
```config
tunnel ngn disconnect time time
no tunnel ngn disconnect time [time]
```

### command_45
- mode: `admin_config`
```config
tunnel ngn bandwidth bandwidth [arrivepermit=switch]
no tunnel ngn bandwidth [bandwidth arrivepermit=switch]
```

### tunnel ngn arrive permit permit
- mode: `admin_config`
```config
tunnel ngn arrive permit permit
no tunnel ngn arrive permit [permit]
```

### tunnel ngn call permit permit
- mode: `admin_config`
```config
tunnel ngn call permit permit
no tunnel ngn call permit [permit]
```

### tunnel ngn interface lan
- mode: `admin_config`
```config
tunnel ngn interface lan
no tunnel ngn interface [lan]
```

### tunnel ngn fallback remote_tel ...
- mode: `admin_config`
```config
tunnel ngn fallback remote_tel ...
no tunnel ngn fallback [remote_tel ...]
```

### tunnel ngn radius auth use
- mode: `admin_config`
```config
tunnel ngn radius auth use
no tunnel ngn radius auth
```

### show status ngn
- mode: `exec`
```config
show status ngn
```

### syslog [説明]
- mode: `admin_config`
```config
syslog [説明]
```

### command_53
- mode: `admin_config`
```config
ipv6 dhcp prefix prefix_id dhcp-prefix@prefix_interface[sub_prefix/prefix_len]
no ipv6 dhcp prefix prefix_id
```

### command_54
- mode: `admin_config`
```config
ipv6 prefix prefix_id prefix/prefix_len [preferred_lifetime=time] [valid_lifetime=time] [l_flag=switch] [a_flag=switch]
ipv6 prefix prefix_id proxy [preferred_lifetime=time] [valid_lifetime=time] [l_flag=switch] [a_flag=switch]
no ipv6 prefix prefix_id
```

### command_55
- mode: `admin_config`
```config
ipv6 nd ra-rdnss rdnss_id dns_ipv6_address [dns_ipv6_address...] [option=value]
no ipv6 nd ra-rdnss rdnss_id [...]
```

### command_56
- mode: `admin_config`
```config
ipv6 nd ra-dnssl dnssl_id domain_name [domain_name...] [option=value]
no ipv6 nd ra-dnssl dnssl_id [...]
```

### command_57
- mode: `admin_config`
```config
ipv6 nd ra-route-info route_info_id prefix/prefix_len [option=value]
no ipv6 nd ra-route-info route_info_id [...]
```

### command_58
- mode: `admin_config`
```config
ipv6 route network gateway gateway [parameter] [gateway gateway [parameter]]
no ipv6 route network [gateway...]
```

### ipv6 route change log log
- mode: `admin_config`
```config
ipv6 route change log log
no ipv6 route change log [log]
```

### command_60
- mode: `admin_config`
```config
ipv6 filter filter_num pass_reject src_addr[/prefix_len] [dest_addr[/prefix_len] [protocol [src_port_list [dest_port_list]]]]
no ipv6 filter filter_num [pass_reject]
```

### command_61
- mode: `admin_config`
```config
ipv6 filter dynamic dyn_filter_num srcaddr[/prefix_len] dstaddr[/prefix_len] protocol [option ...]
ipv6 filter dynamic dyn_filter_num srcaddr[/prefix_len] dstaddr[/prefix_len] filter filter_list [in filter_list] [out filter_list]
```

### command_62
- mode: `admin_config`
```config
no ipv6 filter dynamic dyn_filter_num [srcaddr ...]
```

### ipv6 nd ns-trigger-dad on [option=value]
- mode: `admin_config`
```config
ipv6 nd ns-trigger-dad on [option=value]
ipv6 nd ns-trigger-dad off
no ipv6 nd ns-trigger-dad [...]
```

### ipv6 nd ns-trigger-dad off
- mode: `admin_config`
```config
ipv6 nd ns-trigger-dad off
```

### pp bind interface
- mode: `admin_config`
```config
pp bind interface
no pp bind [interface]
```

### command_66
- mode: `admin_config`
```config
pp auth accept / pp auth request / pp auth myname / pp auth username / no pp auth accept / no pp auth request / no pp
```

### show status mobile signal-strength [reverse]
- mode: `exec`
```config
show status mobile signal-strength [reverse]
```

### show dpi statistics [all]
- mode: `exec`
```config
show dpi statistics [all]
show dpi statistics application application [detail]
show dpi statistics category category
show dpi statistics address ip_address
```

### dns 5,032,886 5%
- mode: `admin_config`
```config
dns 5,032,886 5%
```

### show dpi cache
- mode: `exec`
```config
show dpi cache
```

### ntp {{ip_address}} 123 51'38"
- mode: `admin_config`
```config
ntp {{ip_address}} 123 51'38"
```

### command_72
- mode: `admin_config`
```config
ntp 2001:0db8:e201:bc01:2951:c821:ba11:bbdd 123 12'56"
```

### show dpi application [category]
- mode: `exec`
```config
show dpi application [category]
show dpi application detail [category]
```

### show dpi category
- mode: `exec`
```config
show dpi category
show dpi category detail
```

### show status dpi
- mode: `exec`
```config
show status dpi
```

### show lan flexible-port [interface]
- mode: `exec`
```config
show lan flexible-port [interface]
```

### show status lbo
- mode: `exec`
```config
show status lbo
```

### show lbo traffic list [application]
- mode: `exec`
```config
show lbo traffic list [application]
```

