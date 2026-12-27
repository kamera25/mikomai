---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: nat-nec_ix-crm_ver10_11_1_2-nat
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

# NEC UNIVERGE IX Network Address Translation (NAT) / NAT (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Network Address Translation (NAT) (/nat)
- 抽出コマンドテンプレート数: 9, 制約ルール数: 0
- 章: NAT

## コマンドテンプレート
### ip nat dynamic list ACCESSLIST-NAME
- mode: `config`
```config
ip nat dynamic list ACCESSLIST-NAME
pool POOL-NAME
no ip nat dynamic list ACCESSLIST-NAME
pool POOL-NAME
```

### ip nat enable
- mode: `config`
```config
ip nat enable
no ip nat enable
```

### ip nat pool POOL-NAME
- mode: `config`
```config
ip nat pool POOL-NAME
START-ADDR END-ADDR
no ip nat pool POOL-NAME
```

### ip nat static {INSIDE-ADDR
- mode: `config`
```config
ip nat static {INSIDE-ADDR
| network INSIDE-ADDR/MASK-LEN}
{OUTSIDE-ADDR
| OUTSIDE-ADDR/MASK-LEN}
no ip nat static {INSIDE-ADDR
| network INSIDE-ADDR/MASK-LEN}
```

### ip nat translation max-entries MAX-ENTRIES
- mode: `config`
```config
ip nat translation max-entries MAX-ENTRIES
ip nat translation timeout {TIME | never}
no ip nat translation
max-entries [MAX-ENTRIES]
no ip nat translation timeout [TIME | never]
```

### show ip nat statistics [INTERFACE]
- mode: `exec`
```config
show ip nat statistics [INTERFACE]
```

### show ip nat translation [INTERFACE] [verbose]
- mode: `exec`
```config
show ip nat translation [INTERFACE] [verbose]
```

### clear ip nat statistics [INTERFACE]
- mode: `config`
```config
clear ip nat statistics [INTERFACE]
```

### clear ip nat translation [INTERFACE]
- mode: `config`
```config
clear ip nat translation [INTERFACE]
```

