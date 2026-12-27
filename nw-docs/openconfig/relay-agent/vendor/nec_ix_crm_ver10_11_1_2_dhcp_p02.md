---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: relay-agent-nec_ix-crm_ver10_11_1_2-dhcp_p02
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
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: relay-agent | Mode: repo]
[OpenConfig: /relay-agent]
[ParentIndex: openconfig/relay-agent/INDEX.md]

# NEC UNIVERGE IX DHCP Relay Agent / DHCP [2/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: DHCP Relay Agent (/relay-agent)
- 抽出コマンドテンプレート数: 10, 制約ルール数: 0
- 章: DHCP [2/2]

## コマンドテンプレート
### show ip dhcp-client binding
- mode: `exec`
```config
show ip dhcp-client binding
```

### show ip dhcp-client statistics
- mode: `exec`
```config
show ip dhcp-client statistics
```

### show ip dhcp-client summary
- mode: `exec`
```config
show ip dhcp-client summary
```

### show ip dhcp lease [detail]
- mode: `exec`
```config
show ip dhcp lease [detail]
```

### show ip dhcp-relay
- mode: `exec`
```config
show ip dhcp-relay
```

### show ip dhcp server
- mode: `exec`
```config
show ip dhcp server
```

### clear ip dhcp lease [IP-ADDRESS]
- mode: `config`
```config
clear ip dhcp lease [IP-ADDRESS]
```

### clear ip dhcp-client binding
- mode: `config`
```config
clear ip dhcp-client binding
```

### clear ip dhcp-client global-counters
- mode: `config`
```config
clear ip dhcp-client global-counters
```

### clear ip dhcp-client interface-counters
- mode: `config`
```config
clear ip dhcp-client interface-counters
```

