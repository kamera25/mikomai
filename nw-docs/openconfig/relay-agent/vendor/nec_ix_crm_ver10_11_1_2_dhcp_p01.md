---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: relay-agent-nec_ix-crm_ver10_11_1_2-dhcp_p01
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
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
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- relay-agent
- nec_ix
- dhcp
- relay
- ip helper-address
- helper-address
- dhcprelay
- リレー
- nec
- univerge
- agent
- crm
- ver10
- assignable-range
- bootfile
- broadcast-bit
- default-gateway
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: relay-agent | Mode: repo]
[OpenConfig: /relay-agent]
[ParentIndex: openconfig/relay-agent/INDEX.md]

# NEC UNIVERGE IX DHCP Relay Agent / DHCP [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: DHCP Relay Agent (/relay-agent)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: DHCP [1/2]

## コマンドテンプレート
### assignable-range LOW-ADDRESS HIGH-
- mode: `config`
```config
assignable-range LOW-ADDRESS HIGH-
ADDRESS
no assignable-range LOW-ADDRESS HIGH-
ADDRESS
```

### bootfile FILE-NAME
- mode: `config`
```config
bootfile FILE-NAME
no bootfile [FILE-NAME]
```

### broadcast-bit validation strict
- mode: `config`
```config
broadcast-bit validation strict
no broadcast-bit validation strict
```

### default-gateway IP-ADDRESS
- mode: `config`
```config
default-gateway IP-ADDRESS
no default-gateway [IP-ADDRESS]
```

### dns-server PRIMARY-ADDRESS [SECONDARY-
- mode: `config`
```config
dns-server PRIMARY-ADDRESS [SECONDARY-
ADDRESS]
no dns-server [PRIMARY-ADDRESS
```

### domain-name DOMAIN-NAME
- mode: `config`
```config
domain-name DOMAIN-NAME
no domain-name [DOMAIN-NAME]
```

### fixed-assignment IP-ADDRESS HW-ADDRESS
- mode: `config`
```config
fixed-assignment IP-ADDRESS HW-ADDRESS
no fixed-assignment IP-ADDRESS [HW-
ADDRESS]
```

### ignore-decline
- mode: `config`
```config
ignore-decline
no ignore-decline
```

### ip dhcp binding PROFILE-NAME
- mode: `config`
```config
ip dhcp binding PROFILE-NAME
no ip dhcp binding PROFILE-NAME
```

### command_10
- mode: `config`
```config
ip dhcp-client authentication delayed-auth secret-
id SECRET-ID [key-type char|hex|secret {0|1}]
key KEY
no ip dhcp-client authentication delayed-auth
secret-id SECRET-ID [key-type
char|hex|secret {0|1}] [key KEY]
```

### ip dhcp enable
- mode: `config`
```config
ip dhcp enable
no ip dhcp enable
```

### ip dhcp excluded-address LOW-ADDRESS
- mode: `config`
```config
ip dhcp excluded-address LOW-ADDRESS
HIGH-ADDRESS
no ip dhcp excluded-address LOW-ADDRESS
HIGH-ADDRESS
8-48
```

### ip dhcp profile PROFILE-NAME
- mode: `config`
```config
ip dhcp profile PROFILE-NAME
no ip dhcp profile PROFILE-NAME
```

### ip dhcp-relay enable
- mode: `config`
```config
ip dhcp-relay enable
no ip dhcp-relay enable
```

### ip dhcp-relay maximum-hop HOPS
- mode: `config`
```config
ip dhcp-relay maximum-hop HOPS
no ip dhcp-relay maximum-hop [HOPS]
```

### ip dhcp-relay minimum-retry-time TIME
- mode: `config`
```config
ip dhcp-relay minimum-retry-time TIME
no ip dhcp-relay minimum-retry-time [TIME]
```

### ip dhcp-relay server IP-ADDRESS [source
- mode: `config`
```config
ip dhcp-relay server IP-ADDRESS [source
SOURCE-ADDRESS]
no ip dhcp-relay server IP-ADDRESS
```

### lease-time {TIME | infinite}
- mode: `config`
```config
lease-time {TIME | infinite}
no lease-time [TIME]
```

### netbios-name-server IP-ADDRESS
- mode: `config`
```config
netbios-name-server IP-ADDRESS
no netbios-name-server [IP-ADDRESS]
```

### next-server NEXT-SERVER
- mode: `config`
```config
next-server NEXT-SERVER
no next-server [NEXT-SERVER]
```

### option OPTION-CODE
- mode: `config`
```config
option OPTION-CODE
{ascii WORD | hex HEX-STRING
| ip ADDRESS [ADDRESS [ADDRESS [...]]]}
no option OPTION-CODE
```

### provisioning ip enable
- mode: `config`
```config
provisioning ip enable
no provisioning ip enable
```

### subnet-mask SUBNET-MASK
- mode: `config`
```config
subnet-mask SUBNET-MASK
no subnet-mask [SUBNET-MASK]
```

### wpad { url URL | auto }
- mode: `config`
```config
wpad { url URL | auto }
no wpad
```

### show ip dhcp profile [PROFILE-NAME]
- mode: `exec`
```config
show ip dhcp profile [PROFILE-NAME]
```

