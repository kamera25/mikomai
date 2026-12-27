---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: relay-agent-nec_ix-crm_ver10_11_1_2-dhcpv6_p02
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
- dhcpv6
- crm
- ver10
- show
- clear
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: relay-agent | Mode: repo]
[OpenConfig: /relay-agent]
[ParentIndex: openconfig/relay-agent/INDEX.md]

# NEC UNIVERGE IX DHCP Relay Agent / DHCPv6 [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: DHCP Relay Agent (/relay-agent)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0
- 章: DHCPv6 [2/2]

## コマンドテンプレート
### show ipv6 dhcp client [INTERFACE]
- mode: `exec`
```config
show ipv6 dhcp client [INTERFACE]
9-39
```

### show ipv6 dhcp server [INTERFACE]
- mode: `exec`
```config
show ipv6 dhcp server [INTERFACE]
```

### clear ipv6 dhcp client
- mode: `config`
```config
clear ipv6 dhcp client
```

### clear ipv6 dhcp server
- mode: `config`
```config
clear ipv6 dhcp server
```

