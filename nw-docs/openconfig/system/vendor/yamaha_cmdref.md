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
- help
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

### show [...] > name
- mode: `exec`
```config
show [...] > name
show [...] >> name
```

### help
- mode: `admin_config`
```config
help
```

### show command
- mode: `exec`
```config
show command
```

### administrator password encrypted
- mode: `admin_config`
```config
administrator password encrypted
```

### login user user [password]
- mode: `admin_config`
```config
login user user [password]
login user user encrypted password
no login user user [password]
```

### login radius use use
- mode: `admin_config`
```config
login radius use use
no login radius use
```

### administrator radius auth use
- mode: `admin_config`
```config
administrator radius auth use
no administrator radius auth [use]
```

### ex-license password password
- mode: `admin_config`
```config
ex-license password password
no ex-license password [password]
```

### register ex-license password
- mode: `admin_config`
```config
register ex-license password
```

### unregister ex-license password
- mode: `admin_config`
```config
unregister ex-license password
```

### import ex-license key [key]
- mode: `admin_config`
```config
import ex-license key [key]
```

### clear ex-license
- mode: `admin_config`
```config
clear ex-license
```

### vrx user user_id password
- mode: `admin_config`
```config
vrx user user_id password
no vrx user [user_id password]
```

### vrx license file directory path
- mode: `admin_config`
```config
vrx license file directory path
no vrx license file directory [path]
```

### vrx license update schedule time1 time2
- mode: `admin_config`
```config
vrx license update schedule time1 time2
no vrx license update schedule [time1 time2]
```

### import vrx license file
- mode: `admin_config`
```config
import vrx license file
```

### export vrx license file
- mode: `admin_config`
```config
export vrx license file
```

### clear vrx license [history]
- mode: `admin_config`
```config
clear vrx license [history]
```

### command_20
- mode: `admin_config`
```config
user attribute [user] attribute=value [attribute=value...]
no user attribute [user...]
```

### disconnect user user [/connection[no]]
- mode: `admin_config`
```config
disconnect user user [/connection[no]]
disconnect user [user]/connection[no]
```

### security class level forget [telnet [ssh]]
- mode: `admin_config`
```config
security class level forget [telnet [ssh]]
no security class [level forget [telnet [ssh]]]
```

### timezone timezone
- mode: `admin_config`
```config
timezone timezone
no timezone [timezone]
```

### date date
- mode: `admin_config`
```config
date date
```

### time time
- mode: `admin_config`
```config
time time
```

### rdate host [syslog]
- mode: `admin_config`
```config
rdate host [syslog]
```

### ntpdate ntp_server [syslog]
- mode: `admin_config`
```config
ntpdate ntp_server [syslog]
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

### console prompt prompt
- mode: `admin_config`
```config
console prompt prompt
no console prompt [prompt]
```

### console character code
- mode: `admin_config`
```config
console character code
no console character [code]
```

### console columns col
- mode: `admin_config`
```config
console columns col
no console columns [col]
```

### console lines lines
- mode: `admin_config`
```config
console lines lines
no console lines [lines]
```

### console info info
- mode: `admin_config`
```config
console info info
no console info [info]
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

### command_42
- mode: `admin_config`
```config
syslog file [crypto password] [name=name] [limit=size] [backup=num] [interval=interval] [line=line]
no syslog file [[crypto password] [name=name] [limit=size] [backup=num] [interval=interval] [line=line]]
```

### command_43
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

### packetdump interface count
- mode: `admin_config`
```config
packetdump interface count
packetdump pp peer_num count
```

### telnetd service service
- mode: `admin_config`
```config
telnetd service service
no telnetd service
```

### telnetd listen port
- mode: `admin_config`
```config
telnetd listen port
no telnetd listen
```

### telnetd host ip_range [ip_range...]
- mode: `admin_config`
```config
telnetd host ip_range [ip_range...]
telnetd host any
telnetd host none
telnetd host lan
no telnetd host
```

### telnetd session num
- mode: `admin_config`
```config
telnetd session num
no telnetd session
```

### line masterclock interface [interface]
- mode: `admin_config`
```config
line masterclock interface [interface]
no line masterclock
```

### system cpu threshold off
- mode: `admin_config`
```config
system cpu threshold off
system cpu threshold cpu1 cpu2 [duration=duration]
no system cpu threshold [cpu1 [cpu2 [duration=duration]]]
```

### system memory threshold off
- mode: `admin_config`
```config
system memory threshold off
system memory threshold memory1 memory2 [duration=duration]
no system memory threshold [memory1 [memory2 [duration=duration]]]
```

### system temperature threshold t1 t2
- mode: `admin_config`
```config
system temperature threshold t1 t2
no system temperature threshold [t1 [t2]]
```

### system power-saving use sw
- mode: `admin_config`
```config
system power-saving use sw
no system power-saving use [sw]
```

### system power-saving rx-idle-sleep interface sw
- mode: `admin_config`
```config
system power-saving rx-idle-sleep interface sw
no system power-saving rx-idle-sleep interface [sw]
```

### ip routing process process
- mode: `admin_config`
```config
ip routing process process
no ip routing process
```

### lan shutdown interface [port...]
- mode: `admin_config`
```config
lan shutdown interface [port...]
no lan shutdown interface [port...]
```

### lan linkup send-wait-time interface time
- mode: `admin_config`
```config
lan linkup send-wait-time interface time
no lan linkup send-wait-time interface [time]
```

### command_61
- mode: `admin_config`
```config
lan port-mirroring interface mirror direction port ... [direction port ...]
lan port-mirroring mirror direction port ... [direction port ...]
no lan port-mirroring interface
no lan port-mirroring
```

### command_62
- mode: `admin_config`
```config
lan type interface_with_swhub speed [port] [speed [port]...] [option=value...]
lan type interface_with_swhub option=value [option=value...]
lan type interface_without_swhub speed [option=value...]
lan type interface_without_swhub option=value [option=value...]
lan type interface mtu=mtu
no lan type interface [...]
```

### command_63
- mode: `admin_config`
```config
lan link-aggregation static link_id interface:port interface:port [interface:port ...]
no lan link-aggregation static link_id [interface:port ...]
```

### lan receive-buffer-size size
- mode: `admin_config`
```config
lan receive-buffer-size size
no lan receive-buffer-size [size]
```

### login timer time
- mode: `admin_config`
```config
login timer time
no login timer [time]
```

### tftp host ip_range [ip_range...]
- mode: `admin_config`
```config
tftp host ip_range [ip_range...]
```

### ip interface wol relay relay
- mode: `admin_config`
```config
ip interface wol relay relay
```

### description id description
- mode: `admin_config`
```config
description id description
no description id [description]
description interface description
no description interface [description]
```

### no tcp log [...]
- mode: `admin_config`
```config
no tcp log [...]
```

### http revision-up permit permit
- mode: `admin_config`
```config
http revision-up permit permit
no http revision-up permit [permit]
```

### http revision-up url url
- mode: `admin_config`
```config
http revision-up url url
no http revision-up url [url]
```

### http revision-up proxy proxy_server [port]
- mode: `admin_config`
```config
http revision-up proxy proxy_server [port]
no http revision-up proxy [proxy_server [port]]
```

### http revision-up timeout time
- mode: `admin_config`
```config
http revision-up timeout time
no http revision-up timeout [time]
```

### http revision-down permit permit
- mode: `admin_config`
```config
http revision-down permit permit
no http revision-down permit [permit]
```

### operation http revision-up permit permit
- mode: `admin_config`
```config
operation http revision-up permit permit
no operation http revision-up permit [permit]
```

### http revision-up schedule period time1 time2
- mode: `admin_config`
```config
http revision-up schedule period time1 time2
http revision-up schedule startup
no http revision-up schedule [period time1 time2]
no http revision-up schedule startup
```

### sshd service service
- mode: `admin_config`
```config
sshd service service
no sshd service [service]
```

### sshd listen port
- mode: `admin_config`
```config
sshd listen port
no sshd listen [port]
```

### sshd host ip_range [ip_range...]
- mode: `admin_config`
```config
sshd host ip_range [ip_range...]
sshd host any
sshd host none
sshd host lan
no sshd host
```

### sshd session num
- mode: `admin_config`
```config
sshd session num
no sshd session [num]
```

