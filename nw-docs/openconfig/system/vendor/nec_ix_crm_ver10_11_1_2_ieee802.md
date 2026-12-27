---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-nec_ix-crm_ver10_11_1_2-ieee802
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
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
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- system
- nec_ix
- hostname
- domain-name
- dns
- ntp
- clock
- nec
- univerge
- configuration
- operations
- ieee802
- crm
- ver10
- dot1x
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: system | Mode: repo]
[OpenConfig: /system]
[ParentIndex: openconfig/system/INDEX.md]

# NEC UNIVERGE IX System Configuration & Operations / IEEE802.1X (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: System Configuration & Operations (/system)
- 抽出コマンドテンプレート数: 24, 制約ルール数: 0
- 章: IEEE802.1X

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### dot1x access-control {mac-based | port-based}
- mode: `config`
```config
dot1x access-control {mac-based | port-based}
no dot1x access-control[mac-based | port-based]
```

### dot1x accounting {default | LIST_NAME}
- mode: `config`
```config
dot1x accounting {default | LIST_NAME}
no dot1x accounting
```

### dot1x authentication {default | LIST_NAME}
- mode: `config`
```config
dot1x authentication {default | LIST_NAME}
no dot1x authentication
```

### dot1x dynamic-vlan
- mode: `config`
```config
dot1x dynamic-vlan
no dot1x dynamic-vlan
```

### dot1x enable
- mode: `config`
```config
dot1x enable
no dot1x enable
```

### dot1x event failure action bridge-group
- mode: `config`
```config
dot1x event failure action bridge-group
IEEE802.1X
FAILURE-VLAN-ID
dot1x event timeout action bridge-group
TIMEOUT-VLAN-ID
no event failure action bridge-group
```

### dot1x ignore-address
- mode: `config`
```config
dot1x ignore-address
{broadcast | multicast | MAC-ADDRESS}
no dot1x ignore-address
{broadcast | multicast | MAC-ADDRESS}
```

### dot1x max-req NUM
- mode: `config`
```config
dot1x max-req NUM
no dot1x max-req [NUM]
```

### dot1x max-supplicants NUM
- mode: `config`
```config
dot1x max-supplicants NUM
no dot1x max-supplicants [NUM]
```

### dot1x multiple-host
- mode: `config`
```config
dot1x multiple-host
no dot1x multiple-host
```

### dot1x port-control auto
- mode: `config`
```config
dot1x port-control auto
dot1x port-control force-authorized
dot1x port-control force-unauthorized
dot1x port-control direction {both | in}
dot1x port-control suppress-logging authorized
dot1x port-control suppress-logging unauthorized
```

### dot1x quarantine attribute
- mode: `config`
```config
dot1x quarantine attribute
{filter-id | tunnel-private-group-id}
no dot1x quarantine attribute
```

### dot1x quarantine enable
- mode: `config`
```config
dot1x quarantine enable
no dot1x quarantine enable
```

### dot1x quarantine filter {default | ID}
- mode: `config`
```config
dot1x quarantine filter {default | ID}
ip ADDRESS
dot1x quarantine filter {default | ID}
ipv6 ADDRESS
no dot1x quarantine filter {default | ID}
```

### dot1x quarantine suppress-logging {pass | drop}
- mode: `config`
```config
dot1x quarantine suppress-logging {pass | drop}
no dot1x quarantine suppress-logging
```

### dot1x reauthentication
- mode: `config`
```config
dot1x reauthentication
no dot1x reauthentication
```

### dot1x supplicant-detection
- mode: `config`
```config
dot1x supplicant-detection
{shortcut | full | disable}
IEEE802.1X
no dot1x supplicant-detection
```

### dot1x timeout quiet-period QUIET-PERIOD
- mode: `config`
```config
dot1x timeout quiet-period QUIET-PERIOD
dot1x timeout reauth-period
{REAUTH-PERIOD | server}
dot1x timeout server-timeout SERVER-TOUT
dot1x timeout supp-timeout SUPP-TOUT
dot1x timeout tx-period TX-PERIOD
```

### dot1x version NUM
- mode: `config`
```config
dot1x version NUM
no dot1x version
```

### show dot1x interface [INTERFACE]
- mode: `exec`
```config
show dot1x interface [INTERFACE]
```

### show dot1x statistics [INTERFACE]
- mode: `exec`
```config
show dot1x statistics [INTERFACE]
```

### show dot1x supplicant [INTERFACE]
- mode: `exec`
```config
show dot1x supplicant [INTERFACE]
```

### clear dot1x statistics [INTERFACE] [MAC-
- mode: `config`
```config
clear dot1x statistics [INTERFACE] [MAC-
ADDRESS]
```

### clear dot1x supplicant [INTERFACE] [MAC-
- mode: `config`
```config
clear dot1x supplicant [INTERFACE] [MAC-
IEEE802.1X
ADDRESS]
```

