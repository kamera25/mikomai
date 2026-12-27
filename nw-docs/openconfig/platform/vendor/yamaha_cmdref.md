---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: platform-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: platform
category: operational
command_type: configure
openconfig_paths:
- /components/component
yang_modules:
- platform/openconfig-platform-boot-loader.yang
- platform/openconfig-platform-common.yang
- platform/openconfig-platform-controller-card.yang
- platform/openconfig-platform-cpu.yang
- platform/openconfig-platform-ext.yang
parent_index: openconfig/platform/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- platform
- yamaha
- component
- chassis
- linecard
- fan
- psu
- rtx
- hardware
- inventory
- cmdref
- usbhost
- sd
- external-memory
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: platform | Mode: repo]
[OpenConfig: /components/component]
[ParentIndex: openconfig/platform/INDEX.md]

# Yamaha RTX Platform Hardware & Inventory (cmdref)

## 共通概念
- OpenConfig領域: Platform Hardware & Inventory (/components/component)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### usbhost use switch
- mode: `admin_config`
```config
usbhost use switch
no usbhost use [switch]
```

### usbhost overcurrent duration duration
- mode: `admin_config`
```config
usbhost overcurrent duration duration
no usbhost overcurrent duration [duration]
```

### sd use switch
- mode: `admin_config`
```config
sd use switch
no sd use [switch]
```

### external-memory cache mode mode
- mode: `admin_config`
```config
external-memory cache mode mode
no external-memory cache mode [mode]
```

### command_5
- mode: `admin_config`
```config
external-memory accelerator cache size interface size
no external-memory accelerator cache size interface [size]
```

### command_6
- mode: `admin_config`
```config
external-memory statistics filename prefix prefix [crypto password] [max-filenum=filenum] [interval=minute]
no external-memory statistics filename prefix [prefix [crypto password] [max-filenum=filenum] [interval=minute]]
```

### command_7
- mode: `admin_config`
```config
external-memory syslog filename name [crypto password] [limit=size] [backup=num] [interval=interval] [line=line]
no external-memory syslog filename [name]
```

### operation external-memory download permit switch
- mode: `admin_config`
```config
operation external-memory download permit switch
no operation external-memory download permit [switch]
```

### external-memory boot permit switch
- mode: `admin_config`
```config
external-memory boot permit switch
no external-memory boot permit [switch]
```

### external-memory boot timeout time
- mode: `admin_config`
```config
external-memory boot timeout time
no external-memory boot timeout [time]
```

### external-memory exec filename from [to]
- mode: `admin_config`
```config
external-memory exec filename from [to]
external-memory exec filename off
no external-memory exec filename [from] [to]
no external-memory exec filename [off]
```

### command_12
- mode: `admin_config`
```config
external-memory config filename from[,from] [to] [password]
external-memory config filename off
no external-memory config filename [from] [to] [password]
no external-memory config filename [off]
```

### external-memory auto-search time time
- mode: `admin_config`
```config
external-memory auto-search time time
no external-memory auto-search time [time]
```

### execute batch
- mode: `admin_config`
```config
execute batch
```

### command_15
- mode: `admin_config`
```config
external-memory batch filename batchfile [logfile]
no external-memory batch filename [batchfile [logfile]]
```

### external-memory performance-test go interface
- mode: `admin_config`
```config
external-memory performance-test go interface
```

### command_17
- mode: `admin_config`
```config
operation button function download function [script_file [args ...]]
no operation button function download [function [script_file [args ...]]]
```

### operation execute batch permit permit
- mode: `admin_config`
```config
operation execute batch permit permit
no operation execute batch permit [permit]
```

### external-memory dpi signature directory path
- mode: `admin_config`
```config
external-memory dpi signature directory path
no external-memory dpi signature directory [path]
```

### command_20
- mode: `admin_config`
```config
operation button function func function [script_file [args ...]]
no operation button function func [function [script_file [args ...]]]
```

### statistics type sw
- mode: `admin_config`
```config
statistics type sw
no statistics type [sw]
```

### show arp [interface]
- mode: `exec`
```config
show arp [interface]
```

### show status interface
- mode: `exec`
```config
show status interface
```

### show status pp [peer_num]
- mode: `exec`
```config
show status pp [peer_num]
```

### show ip route [destination]
- mode: `exec`
```config
show ip route [destination]
show ip route detail
show ip route summary
```

### show ipv6 route
- mode: `exec`
```config
show ipv6 route
show ipv6 route detail
show ipv6 route summary
```

### show ipv6 neighbor cache [interface]
- mode: `exec`
```config
show ipv6 neighbor cache [interface]
show ipv6 neighbor cache [interface] summary
```

### show bridge learning bridge_interface
- mode: `exec`
```config
show bridge learning bridge_interface
```

### show ipsec sa [id]
- mode: `exec`
```config
show ipsec sa [id]
show ipsec sa gateway [gateway_id] [detail]
```

### show pki certificate summary [cert_id]
- mode: `exec`
```config
show pki certificate summary [cert_id]
show pki certificate summary https
```

### show pki crl [crl_id]
- mode: `exec`
```config
show pki crl [crl_id]
```

### show status vrrp [interface [vrid]]
- mode: `exec`
```config
show status vrrp [interface [vrid]]
```

### command_33
- mode: `exec`
```config
show nat descriptor address [nat_descriptor] [detail]
```

### show nat descriptor interface bind interface
- mode: `exec`
```config
show nat descriptor interface bind interface
show nat descriptor interface bind pp
show nat descriptor interface bind tunnel
```

### show nat descriptor interface address interface
- mode: `exec`
```config
show nat descriptor interface address interface
show nat descriptor interface address pp peer_num
show nat descriptor interface address tunnel tunnel_num
```

### command_36
- mode: `exec`
```config
show nat descriptor masquerade port [nat_descriptor] summary
```

### command_37
- mode: `exec`
```config
show nat descriptor masquerade session [nat_descriptor] summary
```

### command_38
- mode: `exec`
```config
show nat descriptor masquerade session statistics [nat_descriptor]
```

### command_39
- mode: `exec`
```config
show nat descriptor masquerade session peak [nat_descriptor]
```

### show status l2tp [tunnel tunnel_num]
- mode: `exec`
```config
show status l2tp [tunnel tunnel_num]
```

### show status ipip [tunnel tunnel_num]
- mode: `exec`
```config
show status ipip [tunnel tunnel_num]
```

### show status ospf info
- mode: `exec`
```config
show status ospf info
```

### show status bgp neighbor [ip-address]
- mode: `exec`
```config
show status bgp neighbor [ip-address]
show status bgp neighbor ip-address route-type
```

### show status dhcp [summary] [scope_n]
- mode: `exec`
```config
show status dhcp [summary] [scope_n]
```

### show status dhcpc
- mode: `exec`
```config
show status dhcpc
```

### show status backup
- mode: `exec`
```config
show status backup
```

### show ip connection
- mode: `exec`
```config
show ip connection
show ip connection interface [direction] [ip_address]
show ip connection pp peer_num [direction] [ip_address]
show ip connection tunnel tunnel_num [direction] [ip_address]
show ip connection summary
show ip connection detail
```

### show ipv6 connection
- mode: `exec`
```config
show ipv6 connection
show ipv6 connection interface [direction] [ipv6_address]
show ipv6 connection pp peer_num [direction] [ipv6_address]
show ipv6 connection tunnel tunnel_num [direction] [ipv6_address]
show ipv6 connection summary
show ipv6 connection detail
```

### show status ip keepalive
- mode: `exec`
```config
show status ip keepalive
```

### show ip intrusion detection
- mode: `exec`
```config
show ip intrusion detection
show ip intrusion detection interface [direction]
show ip intrusion detection pp [peer_num [direction]]
show ip intrusion detection tunnel [tunnel_num [direction]]
```

### show pp connect time [peer_num]
- mode: `exec`
```config
show pp connect time [peer_num]
```

### show status netvolante-dns interface
- mode: `exec`
```config
show status netvolante-dns interface
show status netvolante-dns pp [peer_num]
```

### command_53
- mode: `exec`
```config
show status switching-hub macaddress [interface [port]] [mac_address]
```

### show status tunnel [tunnel_num]
- mode: `exec`
```config
show status tunnel [tunnel_num]
show status tunnel [state]
show status tunnel [name=name]
```

### show status vlan [interface/sub_interface]
- mode: `exec`
```config
show status vlan [interface/sub_interface]
```

### show status mail service [template_id] [debug]
- mode: `exec`
```config
show status mail service [template_id] [debug]
```

### show status storage interface [detail]
- mode: `exec`
```config
show status storage interface [detail]
```

### show status user
- mode: `exec`
```config
show status user
```

### show status user history
- mode: `exec`
```config
show status user history
```

### show status packet-buffer [group]
- mode: `exec`
```config
show status packet-buffer [group]
```

### show status qos info [interface [class]]
- mode: `exec`
```config
show status qos info [interface [class]]
```

### show status cooperation type [id]
- mode: `exec`
```config
show status cooperation type [id]
```

### show ipv6 ospf info
- mode: `exec`
```config
show ipv6 ospf info
```

### show url filter
- mode: `exec`
```config
show url filter
show url filter interface
show url filter pp [peer_num]
show url filter tunnel [tunnel_num]
```

### show url filter external-database
- mode: `exec`
```config
show url filter external-database
show url filter external-database [interface]
show url filter external-database pp [peer_num]
show url filter external-database tunnel [tunnel_num]
```

### show url filter external-database id [database]
- mode: `exec`
```config
show url filter external-database id [database]
```

### show status usbhost [modem]
- mode: `exec`
```config
show status usbhost [modem]
```

### show status sd
- mode: `exec`
```config
show status sd
```

### show status rtfs
- mode: `exec`
```config
show status rtfs
```

### show status boot [num]
- mode: `exec`
```config
show status boot [num]
```

### show status switch control [interface]
- mode: `exec`
```config
show status switch control [interface]
```

### show status switch control route backup route
- mode: `exec`
```config
show status switch control route backup route
```

### show dns cache
- mode: `exec`
```config
show dns cache
```

### show status license [vrx [all]]
- mode: `exec`
```config
show status license [vrx [all]]
```

### show status license authentication
- mode: `exec`
```config
show status license authentication
```

### show status packet-scheduling
- mode: `exec`
```config
show status packet-scheduling
```

### show status status-led [history]
- mode: `exec`
```config
show status status-led [history]
```

### show lan-map interface [detail]
- mode: `exec`
```config
show lan-map interface [detail]
```

### show copyright [detail]
- mode: `exec`
```config
show copyright [detail]
show copyright detail [software]
show copyright [detail [license [version]]
```

### show copyright common-license [license]
- mode: `exec`
```config
show copyright common-license [license]
```

