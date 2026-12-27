---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: relay-agent-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: relay-agent
category: configuration
command_type: configure
openconfig_paths:
- /relay-agent
yang_modules:
- relay-agent/openconfig-relay-agent.yang
parent_index: openconfig/relay-agent/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- relay-agent
- yamaha
- dhcp
- relay
- ip helper-address
- helper-address
- dhcprelay
- リレー
- rtx
- agent
- cmdref
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: relay-agent | Mode: repo]
[OpenConfig: /relay-agent]
[ParentIndex: openconfig/relay-agent/INDEX.md]

# Yamaha RTX DHCP Relay Agent (cmdref)

## 共通概念
- OpenConfig領域: DHCP Relay Agent (/relay-agent)
- 抽出コマンドテンプレート数: 21, 制約ルール数: 0

## コマンドテンプレート
### dhcp service type
- mode: `admin_config`
```config
dhcp service type
no dhcp service [type]
```

### dhcp server rfc2131 compliant comp
- mode: `admin_config`
```config
dhcp server rfc2131 compliant comp
dhcp server rfc2131 compliant [except] function [function..]
no dhcp server rfc2131 compliant
```

### dhcp duplicate check check1 check2
- mode: `admin_config`
```config
dhcp duplicate check check1 check2
no dhcp duplicate check
```

### command_4
- mode: `admin_config`
```config
dhcp scope scope_num ip_address-ip_address/netmask [except ex_ip ...] [gateway gw_ip] [expire time] [maxexpire time]
no dhcp scope scope_num [ip_address-ip_address/netmask [except ex_ip...] [gateway gw_ip] [expire time] [maxexpire
time]]
```

### dhcp scope bind scope_num ip_address [type] id
- mode: `admin_config`
```config
dhcp scope bind scope_num ip_address [type] id
dhcp scope bind scope_num ip_address mac_address
dhcp scope bind scope_num ip_address ipcp
dhcp scope bind scope_num ip_address-ip_address mac_address
no dhcp scope bind scope_num ip_address
no dhcp scope bind scope_num ip_address-ip_address
```

### command_6
- mode: `admin_config`
```config
dhcp scope lease type scope_num type [fallback=fallback_scope_num]
no dhcp scope lease type scope_num [type ...]
```

### command_7
- mode: `admin_config`
```config
dhcp convert lease to bind scope_n [except] [idx [...]]
```

### command_8
- mode: `admin_config`
```config
dhcp scope option scope_num option=value [option=value...]
no dhcp scope option scope_num [...]
```

### dhcp manual lease ip_address [type] id
- mode: `admin_config`
```config
dhcp manual lease ip_address [type] id
dhcp manual lease ip_address mac_address
dhcp manual lease ip_address ipcp
```

### dhcp manual release ip_address
- mode: `admin_config`
```config
dhcp manual release ip_address
```

### dhcp relay server host1 [host2 [host3 [host4]]]
- mode: `admin_config`
```config
dhcp relay server host1 [host2 [host3 [host4]]]
no dhcp relay server
```

### dhcp relay srcport port
- mode: `admin_config`
```config
dhcp relay srcport port
no dhcp relay srcport [port]
```

### dhcp relay select type
- mode: `admin_config`
```config
dhcp relay select type
no dhcp relay select [type]
```

### dhcp relay threshold time
- mode: `admin_config`
```config
dhcp relay threshold time
no dhcp relay threshold [time]
```

### command_15
- mode: `admin_config`
```config
ip interface dhcp service type [host1 [host2 [host3 [host4]]]]
no ip interface dhcp service
```

### dhcp client hostname interface primary host
- mode: `admin_config`
```config
dhcp client hostname interface primary host
dhcp client hostname interface secondary host
dhcp client hostname pp peer_num host
dhcp client hostname pool pool_num host
no dhcp client hostname interface primary [host]
no dhcp client hostname interface secondary [host]
```

### ip interface dhcp lease time time
- mode: `admin_config`
```config
ip interface dhcp lease time time
no ip interface dhcp lease time [time]
```

### ip interface dhcp retry retry interval
- mode: `admin_config`
```config
ip interface dhcp retry retry interval
no ip interface dhcp retry [retry interval]
```

### command_19
- mode: `admin_config`
```config
dhcp client client-identifier interface primary [type type] id
dhcp client client-identifier interface secondary [type type] id
dhcp client client-identifier pp peer_num [type type] id
dhcp client client-identifier pool pool_num [type type] id
no dhcp client client-identifier interface primary
no dhcp client client-identifier interface secondary
```

### command_20
- mode: `admin_config`
```config
dhcp client option interface primary option=value
dhcp client option interface secondary option=value
dhcp client option pp peer_num option=value
dhcp client option pool pool_num option=value
no dhcp client option interface primary [option=value]
no dhcp client option interface secondary [option=value]
```

### dhcp client release linkdown switch [time]
- mode: `admin_config`
```config
dhcp client release linkdown switch [time]
no dhcp client release linkdown [switch [time]]
```

