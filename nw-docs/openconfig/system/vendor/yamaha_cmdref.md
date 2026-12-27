---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: system
category: configuration
command_type: configure
openconfig_paths:
- /system
yang_modules:
- system/openconfig-aaa-radius.yang
- system/openconfig-aaa-tacacs.yang
- system/openconfig-aaa-types.yang
- system/openconfig-aaa.yang
- system/openconfig-alarm-types.yang
parent_index: openconfig/system/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- system
- yamaha
- hostname
- domain-name
- dns
- ntp
- clock
- rtx
- configuration
- operations
- cmdref
- show
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# Yamaha RTX System Configuration & Operations (cmdref)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### show [...] | grep [-i] [-v] [-w] pattern
- mode: `exec`
```config
show [...] | grep [-i] [-v] [-w] pattern
```

### show config | grep ip | grep lan
- mode: `exec`
```config
show config | grep ip | grep lan
show config | grep ip | less
```

### show [...] | less
- mode: `exec`
```config
show [...] | less
```

### show [...] > name
- mode: `exec`
```config
show [...] > name
show [...] >> name
```

### show command
- mode: `exec`
```config
show command
```

### administrator password
- mode: `admin_config`
```config
administrator password
```

### administrator password encrypted
- mode: `admin_config`
```config
administrator password encrypted
```

### administrator radius auth use
- mode: `admin_config`
```config
administrator radius auth use
no administrator radius auth [use]
```

### ntp local address ip_address
- mode: `admin_config`
```config
ntp local address ip_address
no ntp local address
```

### ntp backward-compatibility comp
- mode: `admin_config`
```config
ntp backward-compatibility comp
no ntp backward-compatibility [comp]
```

### syslog host host
- mode: `admin_config`
```config
syslog host host
no syslog host [host]
```

### syslog format type type
- mode: `admin_config`
```config
syslog format type type
no syslog format type [type]
```

### syslog facility facility
- mode: `admin_config`
```config
syslog facility facility
no syslog facility [facility]
```

### syslog format hostname text name
- mode: `admin_config`
```config
syslog format hostname text name
no syslog format hostname [text [name]]
```

### syslog notice notice
- mode: `admin_config`
```config
syslog notice notice
no syslog notice [notice]
```

### syslog info info
- mode: `admin_config`
```config
syslog info info
no syslog info [info]
```

### syslog debug debug
- mode: `admin_config`
```config
syslog debug debug
no syslog debug [debug]
```

### command_18
- mode: `admin_config`
```config
syslog file [crypto password] [name=name] [limit=size] [backup=num] [interval=interval] [line=line]
no syslog file [[crypto password] [name=name] [limit=size] [backup=num] [interval=interval] [line=line]]
```

### command_19
- mode: `admin_config`
```config
syslog mount-server filename name [crypto password] [limit=size] [backup=num]
no syslog mount-server filename [name [crypto password] [limit=size] [backup=num]]
```

### syslog local address address
- mode: `admin_config`
```config
syslog local address address
no syslog local address [address]
```

### syslog srcport port
- mode: `admin_config`
```config
syslog srcport port
no syslog srcport [port]
```

### syslog execute command switch
- mode: `admin_config`
```config
syslog execute command switch
no syslog execute command [switch]
```

### description id description
- mode: `admin_config`
```config
description id description
no description id [description]
description interface description
no description interface [description]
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

### command_26
- mode: `exec`
```config
show sshd host key [type=fingerprint [hash_algorithm]]
```

### command_27
- mode: `exec`
```config
show sshd authorized-keys [user] [type=fingerprint [hash_algorithm]]
show sshd authorized-keys * [type=fingerprint [hash_algorithm]]
```

### show ip route
- mode: `exec`
```config
show ip route
show ip connection
```

### snmp host host [ro_community [rw_community]]
- mode: `admin_config`
```config
snmp host host [ro_community [rw_community]]
no snmp host [host]
```

### snmp community read-only name
- mode: `admin_config`
```config
snmp community read-only name
no snmp community read-only
```

### snmp community read-write name
- mode: `admin_config`
```config
snmp community read-write name
no snmp community read-write
```

### snmp trap host host [community]
- mode: `admin_config`
```config
snmp trap host host [community]
no snmp trap host host
```

### snmp trap community name
- mode: `admin_config`
```config
snmp trap community name
no snmp trap community
```

### snmpv2c host host [ro_community [rw_community]]
- mode: `admin_config`
```config
snmpv2c host host [ro_community [rw_community]]
no snmpv2c host [host]
```

### snmpv2c community read-only name
- mode: `admin_config`
```config
snmpv2c community read-only name
no snmpv2c community read-only
```

### snmpv2c community read-write name
- mode: `admin_config`
```config
snmpv2c community read-write name
no snmpv2c community read-write
```

### snmpv2c trap host host [type [community]]
- mode: `admin_config`
```config
snmpv2c trap host host [type [community]]
no snmpv2c trap host host
```

### snmpv2c trap community name
- mode: `admin_config`
```config
snmpv2c trap community name
no snmpv2c trap community
```

### snmpv3 engine id engine_id
- mode: `admin_config`
```config
snmpv3 engine id engine_id
no snmpv3 engine id
```

### snmpv3 context name name
- mode: `admin_config`
```config
snmpv3 context name name
```

### no snmpv3 context name
- mode: `admin_config`
```config
no snmpv3 context name
```

### command_42
- mode: `admin_config`
```config
snmpv3 usm user user_id name [group group_id] [auth auth_pass [priv priv_pass]]
no snmpv3 usm user user_id
```

### snmpv3 host host user user_id ...
- mode: `admin_config`
```config
snmpv3 host host user user_id ...
snmpv3 host none
no snmpv3 host [host]
```

### snmpv3 vacm view view_id type oid [type oid ...]
- mode: `admin_config`
```config
snmpv3 vacm view view_id type oid [type oid ...]
no snmpv3 vacm view view_id
```

### command_45
- mode: `admin_config`
```config
snmpv3 vacm access group_id read read_view write write_view
no snmpv3 vacm access group_id
```

### snmpv3 trap host host [type] user user_id
- mode: `admin_config`
```config
snmpv3 trap host host [type] user user_id
no snmpv3 trap host host
```

### snmp local address ip_address
- mode: `admin_config`
```config
snmp local address ip_address
no snmp local address
```

### snmp syscontact name
- mode: `admin_config`
```config
snmp syscontact name
no snmp syscontact
```

### snmp syslocation name
- mode: `admin_config`
```config
snmp syslocation name
no snmp syslocation
```

### snmp sysname name
- mode: `admin_config`
```config
snmp sysname name
no snmp sysname
```

### snmp trap enable snmp trap [trap...]
- mode: `admin_config`
```config
snmp trap enable snmp trap [trap...]
snmp trap enable snmp all
```

### no snmp trap enable snmp
- mode: `admin_config`
```config
no snmp trap enable snmp
```

### snmp trap enable snmp all
- mode: `admin_config`
```config
snmp trap enable snmp all
```

### snmp trap cpu threshold switch
- mode: `admin_config`
```config
snmp trap cpu threshold switch
no snmp trap cpu threshold
```

### snmp trap memory threshold switch
- mode: `admin_config`
```config
snmp trap memory threshold switch
no snmp trap memory threshold
```

### snmp trap delay-timer [wait]
- mode: `admin_config`
```config
snmp trap delay-timer [wait]
snmp trap delay-timer off
no snmp trap delay-timer [wait]
```

### snmp trap send linkdown interface switch
- mode: `admin_config`
```config
snmp trap send linkdown interface switch
snmp trap send linkdown pp peer_num switch
snmp trap send linkdown tunnel tunnel_num switch
no snmp trap send linkdown interface
no snmp trap send linkdown pp peer_num
no snmp trap send linkdown tunnel tunnel_num
```

### snmp yrifppdisplayatmib2 switch
- mode: `admin_config`
```config
snmp yrifppdisplayatmib2 switch
no snmp yrifppdisplayatmib2
```

### snmp yriftunneldisplayatmib2 switch
- mode: `admin_config`
```config
snmp yriftunneldisplayatmib2 switch
no snmp yriftunneldisplayatmib2
```

### snmp yrifswitchdisplayatmib2 switch
- mode: `admin_config`
```config
snmp yrifswitchdisplayatmib2 switch
no snmp yrifswitchdisplayatmib2
```

### snmp display ipcp force switch
- mode: `admin_config`
```config
snmp display ipcp force switch
no snmp display ipcp force
```

### command_62
- mode: `admin_config`
```config
snmp trap link-updown separate-l2switch-port interface switch
no snmp trap link-updown separate-l2switch-port interface
```

### snmp trap mobile signal-strength switch [level]
- mode: `admin_config`
```config
snmp trap mobile signal-strength switch [level]
no snmp trap mobile signal-strength [switch [level]]
```

### snmp ifindex switch static index index switch
- mode: `admin_config`
```config
snmp ifindex switch static index index switch
no snmp ifindex switch static index index [switch]
```

### snmp yrswindex switch static index index switch
- mode: `admin_config`
```config
snmp yrswindex switch static index index switch
no snmp yrswindex switch static index index [switch]
```

### snmp trap enable switch switch trap [trap...]
- mode: `admin_config`
```config
snmp trap enable switch switch trap [trap...]
snmp trap enable switch switch all
snmp trap enable switch switch none
no snmp trap enable switch switch
```

### snmp trap enable switch default all
- mode: `admin_config`
```config
snmp trap enable switch default all
```

### snmp trap enable switch common trap [trap...]
- mode: `admin_config`
```config
snmp trap enable switch common trap [trap...]
snmp trap enable switch common all
snmp trap enable switch common none
no snmp trap enable switch common
```

### snmp trap enable switch common all
- mode: `admin_config`
```config
snmp trap enable switch common all
```

### dns service service
- mode: `admin_config`
```config
dns service service
no dns service [service]
```

### command_71
- mode: `admin_config`
```config
dns server ip_address [edns=sw] [nat46=tunnel_num] [ip_address [edns=sw] [nat46=tunnel_num]...]
no dns server [ip_address [edns=sw] [nat46=tunnel_num]...]
```

### dns domain domain_name
- mode: `admin_config`
```config
dns domain domain_name
no dns domain [domain_name]
```

### dns server pp peer_num [edns=sw]
- mode: `admin_config`
```config
dns server pp peer_num [edns=sw]
no dns server pp [peer_num [edns=sw]]
```

### dns server pp 2
- mode: `admin_config`
```config
dns server pp 2
```

### command_75
- mode: `admin_config`
```config
dns server dhcp interface [edns=sw] [nat46=tunnel_num]
no dns server dhcp
```

### dns notice order protocol server [server]
- mode: `admin_config`
```config
dns notice order protocol server [server]
no dns notice order protocol [server [server]]
```

### dns private address spoof spoof
- mode: `admin_config`
```config
dns private address spoof spoof
no dns private address spoof [spoof]
```

### dns service aaaa filter switch
- mode: `admin_config`
```config
dns service aaaa filter switch
no dns service aaaa filter [switch]
```

### dns syslog resolv resolv
- mode: `admin_config`
```config
dns syslog resolv resolv
no dns syslog resolv [resolv]
```

### command_80
- mode: `admin_config`
```config
dns server select id server [edns=sw] [nat46=tunnel_num] [server2 [edns=sw] [nat46=tunnel_num]] [type] query [original-
```

