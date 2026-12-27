---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: interfaces-nec_ix-crm_ver10_11_1_2-ngn_p01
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
- ngn
- crm
- ver10
- bandwidth
- dialer
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: interfaces | Mode: repo]
[OpenConfig: /interfaces/interface]
[ParentIndex: openconfig/interfaces/INDEX.md]

# NEC UNIVERGE IX Interfaces & IP Addressing / NGN [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Interfaces & IP Addressing (/interfaces/interface)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: NGN [1/2]

## コマンドテンプレート
### bandwidth BANDWIDTH
- mode: `config`
```config
bandwidth BANDWIDTH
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
no dialer outbound-call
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

### dialer string PHONE-NUMBER
- mode: `config`
```config
dialer string PHONE-NUMBER
no dialer string [PHONE-NUMBER]
```

### dialer total-time TIME [disconnect]
- mode: `config`
```config
dialer total-time TIME [disconnect]
no dialer total-time TIME [disconnect]
```

### forced-disconnect-time TIME
- mode: `config`
```config
forced-disconnect-time TIME
no forced-disconnect-time
```

### idle-time IDLE-TIME [DIRECTION]
- mode: `config`
```config
idle-time IDLE-TIME [DIRECTION]
no idle-time
```

### ngn authentication radius
- mode: `config`
```config
ngn authentication radius
no ngn authentication radius
```

### ngn binding INTERFACE PROFILE-NAME {ike-
- mode: `config-if`
```config
ngn binding INTERFACE PROFILE-NAME {ike-
policy IKE-POLICY | ikev2}
no ngn binding
```

### ngn binding-connect-group NAME
- mode: `config`
```config
ngn binding-connect-group NAME
no ngn binding-connect-group
```

### ngn connect-group NAME max-connections
- mode: `config`
```config
ngn connect-group NAME max-connections
LIMIT
no ngn connect-group NAME
```

### ngn domain DOMAIN
- mode: `config`
```config
ngn domain DOMAIN
no ngn domain
```

### ngn history max-records MAX-RECORDS
- mode: `config`
```config
ngn history max-records MAX-RECORDS
no ngn history max-records
```

### ngn interface-type private
- mode: `config`
```config
ngn interface-type private
no ngn interface-type
```

### ngn ip enable
- mode: `config`
```config
ngn ip enable
no ngn ip enable
```

### ngn profile PROFILE-NAME
- mode: `config`
```config
ngn profile PROFILE-NAME
no ngn profile PROFILE-NAME
```

### ngn radius-auth password {0|1} PASSWORD
- mode: `config`
```config
ngn radius-auth password {0|1} PASSWORD
no ngn radius-auth password
3-29
```

### ngn server SIP-SERVER-ADDRESS
- mode: `config`
```config
ngn server SIP-SERVER-ADDRESS
no ngn server
```

### ngn subscriber SUBSCRIBER-NUMBER
- mode: `config`
```config
ngn subscriber SUBSCRIBER-NUMBER
no ngn subscriber
```

### ringing-timeout TIME
- mode: `config`
```config
ringing-timeout TIME
no ringing-timeout
```

### show ngn active [TUNNEL-INTERFACE] [detail]
- mode: `exec`
```config
show ngn active [TUNNEL-INTERFACE] [detail]
```

### show ngn history [TUNNEL-INTERFACE]
- mode: `exec`
```config
show ngn history [TUNNEL-INTERFACE]
```

### show ngn statistics
- mode: `exec`
```config
show ngn statistics
```

### show ngn status
- mode: `exec`
```config
show ngn status
```

