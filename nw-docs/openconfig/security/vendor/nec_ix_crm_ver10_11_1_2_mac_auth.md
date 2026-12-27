---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-nec_ix-crm_ver10_11_1_2-mac_auth
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: security
category: configuration
command_type: configure
openconfig_paths:
- /security
yang_modules:
- security/openconfig-security-ike.yang
- security/openconfig-security-ipsec.yang
- security/openconfig-security-types.yang
- security/openconfig-security.yang
parent_index: openconfig/security/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- security
- nec_ix
- ipsec
- ike
- ikev2
- vpn
- sa
- tunnel
- nec
- univerge
- mac認証
- crm
- ver10
- mac-auth
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# NEC UNIVERGE IX Security (IKE / IPsec) / MAC認証 (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 15, 制約ルール数: 0
- 章: MAC認証

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### mac-auth access-control {mac-based | port-
- mode: `config`
```config
mac-auth access-control {mac-based | port-
based}
no mac-auth access-control [mac-based | port-
based]
```

### mac-auth accounting {default | LIST-NAME}
- mode: `config`
```config
mac-auth accounting {default | LIST-NAME}
no mac-auth accounting
```

### mac-auth address-format case upper
- mode: `config`
```config
mac-auth address-format case upper
no mac-auth address-format case [upper]
```

### mac-auth address-format separator
- mode: `config`
```config
mac-auth address-format separator
CHARACTER
no mac-auth address-format separator
```

### mac-auth authentication {default | LIST-NAME}
- mode: `config`
```config
mac-auth authentication {default | LIST-NAME}
no mac-auth authentication
```

### mac-auth dynamic-vlan
- mode: `config`
```config
mac-auth dynamic-vlan
no mac-auth dynamic-vlan
```

### mac-auth enable
- mode: `config`
```config
mac-auth enable
no mac-auth enable
```

### mac-auth event failure action bridge-group
- mode: `config`
```config
mac-auth event failure action bridge-group
FAILURE-VLAN-ID
mac-auth event timeout action bridge-group
TIMEOUT-VLAN-ID
no event failure action bridge-group
no event timeout action bridge-group
```

### mac-auth ignore-address {broadcast | multicast |
- mode: `config`
```config
mac-auth ignore-address {broadcast | multicast |
MAC-ADDRESS}
no mac-auth ignore-address {broadcast |
multicast | MAC-ADDRESS}
```

### mac-auth port-control direction { both | in }
- mode: `config`
```config
mac-auth port-control direction { both | in }
no mac-auth port-control direction [ both | in ]
```

### mac-auth timeout
- mode: `config`
```config
mac-auth timeout
{offline-detection OFFLINE-TOUT
| quiet-period QUIET-PERIOD
| reauth-period REAUTH-PERIOD}
no mac-auth timeout
{offline-detection [OFFLINE -TOUT]
```

### show mac-auth interface [INTERFACE]
- mode: `exec`
```config
show mac-auth interface [INTERFACE]
```

### show mac-auth terminal [{ INTERFACE [MAC-
- mode: `exec`
```config
show mac-auth terminal [{ INTERFACE [MAC-
ADDRESS] } | MAC-ADDRESS] [detail]
```

### clear mac-auth statistics [{INTERFACE [MAC-
- mode: `config-if`
```config
clear mac-auth statistics [{INTERFACE [MAC-
ADDRESS]} | MAC-ADDRESS]
```

### clear mac-auth terminal [{INTERFACE [MAC-
- mode: `config-if`
```config
clear mac-auth terminal [{INTERFACE [MAC-
ADDRESS]}
| MAC-ADDRESS]
```

