---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-nec_ix-crm_ver10_11_1_2-napt
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: nat
category: configuration
command_type: configure
openconfig_paths:
- /nat
yang_modules:
- nat/openconfig-nat.yang
parent_index: openconfig/nat/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- nat
- nec_ix
- napt
- pat
- masquerade
- ip nat
- translation
- nec
- univerge
- network
- address
- crm
- ver10
- ip
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: nat | Mode: repo]
[OpenConfig: /nat]
[ParentIndex: openconfig/nat/INDEX.md]

# NEC UNIVERGE IX Network Address Translation (NAT) / NAPT (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Network Address Translation (NAT) (/nat)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: NAPT

## コマンドテンプレート
### ip napt access-log access-list
- mode: `config`
```config
ip napt access-log access-list
ACCESSLIST-NAME
no ip napt access-log access-list
```

### ip napt access-log send interval INTERVAL count
- mode: `config`
```config
ip napt access-log send interval INTERVAL count
COUNT
no ip napt access-log send
```

### ip napt access-log type TYPE size SIZE
- mode: `config`
```config
ip napt access-log type TYPE size SIZE
```

### ip napt address {ADDRESS | INTERFACE}
- mode: `config`
```config
ip napt address {ADDRESS | INTERFACE}
no ip napt address
```

### ip napt alg PROTOCOL PORT
- mode: `config`
```config
ip napt alg PROTOCOL PORT
no ip napt alg PROTOCOL PORT
```

### ip napt eim-mode [udp-only]
- mode: `config`
```config
ip napt eim-mode [udp-only]
no ip napt eim-mode
```

### ip napt enable [v6pv]
- mode: `config`
```config
ip napt enable [v6pv]
no ip napt enable
```

### ip napt hairpinning
- mode: `config`
```config
ip napt hairpinning
no ip napt hairpinning
```

### ip napt inside list ACCESSLIST-NAME
- mode: `config`
```config
ip napt inside list ACCESSLIST-NAME
```

### ip napt service {NAME | WELLKNOWN-NAME}
- mode: `config`
```config
ip napt service {NAME | WELLKNOWN-NAME}
SERVER-ADDR [PORT-TRANS]
```

### ip napt static {INSIDE-ADDR | INTERFACE}
- mode: `config`
```config
ip napt static {INSIDE-ADDR | INTERFACE}
PROTOCOL PORT-RANGE
no ip napt static {INSIDE-ADDR | INTERFACE}
PROTOCOL PORT-RANGE
```

### ip napt translation max-entries
- mode: `config`
```config
ip napt translation max-entries
{MAX-ENTRIES | per-address MAX-ENTRIES}
ip napt translation
{dns-timeout|gre-timeout|icmp-timeout|tcp-
timeout|udp-timeout} {TIME | never}
ip napt translation syn-timeout TIME
```

### ip napt translation port-range PORT-RANGE
- mode: `config`
```config
ip napt translation port-range PORT-RANGE
no ip napt translation port-range
```

### show ip napt access-log [datetime YEAR
- mode: `exec`
```config
show ip napt access-log [datetime YEAR
MONTH DATE [HOUR [MINUTES]]]
```

### show ip napt access-log send
- mode: `exec`
```config
show ip napt access-log send
```

### show ip napt record [INTERFACE | verbose]
- mode: `exec`
```config
show ip napt record [INTERFACE | verbose]
```

### show ip napt reserve [INTERFACE]
- mode: `exec`
```config
show ip napt reserve [INTERFACE]
```

### show ip napt service [INTERFACE]
- mode: `exec`
```config
show ip napt service [INTERFACE]
```

### show ip napt statistics [INTERFACE]
- mode: `exec`
```config
show ip napt statistics [INTERFACE]
```

### show ip napt translation [INTERFACE]
- mode: `exec`
```config
show ip napt translation [INTERFACE]
```

### clear ip napt record [INTERFACE]
- mode: `config`
```config
clear ip napt record [INTERFACE]
```

### clear ip napt reserve [INTERFACE]
- mode: `config`
```config
clear ip napt reserve [INTERFACE]
```

### clear ip napt service [INTERFACE]
- mode: `config`
```config
clear ip napt service [INTERFACE]
```

### clear ip napt statistics [INTERFACE]
- mode: `config`
```config
clear ip napt statistics [INTERFACE]
```

### clear ip napt translation [INTERFACE]
- mode: `config`
```config
clear ip napt translation [INTERFACE]
```

