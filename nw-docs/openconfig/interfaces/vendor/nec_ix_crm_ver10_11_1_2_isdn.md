---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-isdn
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: interfaces
category: configuration
command_type: configure
openconfig_paths:
- /interfaces/interface
yang_modules:
- interfaces/openconfig-if-8021x.yang
- interfaces/openconfig-if-aggregate.yang
- interfaces/openconfig-if-ethernet-ext.yang
- interfaces/openconfig-if-ethernet.yang
- interfaces/openconfig-if-ip-ext.yang
parent_index: openconfig/interfaces/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- interfaces
- nec_ix
- interface
- ip address
- ipv4
- ipv6
- mtu
- shutdown
- nec
- univerge
- addressing
- isdn
- crm
- ver10
- dialer
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / ISDN (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 18, 制約ルール数: 0
- 章: ISDN

## コマンドテンプレート
### dialer anonymous-caller
- mode: `config`
```config
dialer anonymous-caller
no dialer anonymous-caller
```

### dialer inbound-call
- mode: `config`
```config
dialer inbound-call
no dialer inbound-call
```

### dialer outbound-call
- mode: `config`
```config
dialer outbound-call
ISDN
no dialer outbound-call
```

### dialer priority PRIORITY
- mode: `config`
```config
dialer priority PRIORITY
```

### dialer priority-connection enable
- mode: `config`
```config
dialer priority-connection enable
```

### dialer restraint one-shot start FROM-DAY-TIME
- mode: `config`
```config
dialer restraint one-shot start FROM-DAY-TIME
end TO-DAY-TIME [disconnect]
dialer restraint day start FROM-TIME end TO-
TIME [disconnect]
dialer restraint week start FROM-DAYOFWEEK-
TIME end TO-DAYOFWEEK-TIME
```

### dialer string PARTY-NUMBER[:SUBADDRESS]
- mode: `config`
```config
dialer string PARTY-NUMBER[:SUBADDRESS]
no dialer string [PARTY-
NUMBER[:SUBADDRESS]]
```

### dialer total-time TIME [disconnect]
- mode: `config`
```config
dialer total-time TIME [disconnect]
no dialer total-time
```

### isdn answer1 [PARTY-NUMBER]
- mode: `config`
```config
isdn answer1 [PARTY-NUMBER]
```

### isdn bchan-number-order ascending
- mode: `config`
```config
isdn bchan-number-order ascending
isdn bchan-number-order descending
3-19
```

### isdn history max-records MAX-RECORDS
- mode: `config`
```config
isdn history max-records MAX-RECORDS
no isdn history max-records
```

### isdn switch-type SWITCH-TYPE
- mode: `config`
```config
isdn switch-type SWITCH-TYPE
no isdn switch-type
```

### show dialer device
- mode: `exec`
```config
show dialer device
```

### show dialer interface
- mode: `exec`
```config
show dialer interface
```

### show isdn active [detail]
- mode: `exec`
```config
show isdn active [detail]
```

### show isdn history [detail] [latest] [NUMBER]
- mode: `exec`
```config
show isdn history [detail] [latest] [NUMBER]
```

### clear dialer total-time
- mode: `config`
```config
clear dialer total-time
```

### clear isdn history
- mode: `config`
```config
clear isdn history
```

