---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bgp-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: bgp
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/bgp
yang_modules:
- bgp/openconfig-bgp-common-multiprotocol.yang
- bgp/openconfig-bgp-common-structure.yang
- bgp/openconfig-bgp-common.yang
- bgp/openconfig-bgp-errors.yang
- bgp/openconfig-bgp-global.yang
parent_index: openconfig/bgp/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- bgp
- furukawa_fitelnet
- neighbor
- peer-group
- as-number
- route-reflector
- ebgp
- furukawa
- fitelnet
- border
- gateway
- protocol
- cmd
- refe
- config
- router
- no
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: bgp | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bgp]
[ParentIndex: openconfig/bgp/INDEX.md]

# Furukawa Fitelnet Border Gateway Protocol (BGP) (cmd refe config)

## 共通概念
- OpenConfig領域: Border Gateway Protocol (BGP) (/network-instances/network-instance/protocols/protocol/bgp)
- 抽出コマンドテンプレート数: 30, 制約ルール数: 0

## コマンドテンプレート
### router bgp <AS番号 >
- mode: `config-router`
```config
router bgp <AS番号 >
no router bgp <AS番号>
```

### bgp aggregate-nexthop-check
- mode: `config`
```config
bgp aggregate-nexthop-check
no bgp aggregate-nexthop-check
```

### bgp anvl-dampening-config
- mode: `config`
```config
bgp anvl-dampening-config
no bgp anvl-dampening-config
```

### no bgp extended-asn-cap
- mode: `config`
```config
no bgp extended-asn-cap
bgp extended-asn-cap
```

### no bgp extended-message-cap
- mode: `config`
```config
no bgp extended-message-cap
bgp extended-message-cap
```

### bgp rfc1771-path-select
- mode: `config`
```config
bgp rfc1771-path-select
no bgp rfc1771-path-select
```

### bgp rfc1771-strict
- mode: `config`
```config
bgp rfc1771-strict
no bgp rfc1771-strict
```

### bgp always-compare-med
- mode: `config`
```config
bgp always-compare-med
no bgp always-compare-med
```

### bgp bestpath as-path ignore
- mode: `config`
```config
bgp bestpath as-path ignore
no bgp bestpath as-path ignore
```

### bgp bestpath compare-routerid
- mode: `config`
```config
bgp bestpath compare-routerid
no bgp bestpath compare-routerid
```

### bgp bestpath igp-metric ignore
- mode: `config`
```config
bgp bestpath igp-metric ignore
no bgp bestpath igp-metric ignore
```

### bgp bestpath med missing-as-worst
- mode: `config`
```config
bgp bestpath med missing-as-worst
no bgp bestpath med missing-as-worst
```

### bgp bundle-time <bundle time値 >
- mode: `config`
```config
bgp bundle-time <bundle time値 >
no bgp bundle-time [<bundle time値>]
```

### no bgp client-to-client reflection
- mode: `config`
```config
no bgp client-to-client reflection
bgp client-to-client reflection
```

### bgp cluster-id < クラスタ ID>
- mode: `config`
```config
bgp cluster-id < クラスタ ID>
no bgp cluster-id [< クラスタ ID>]
```

### command_16
- mode: `config`
```config
bgp dampening [<HALFLIFE>[<REUSE> <SUPPRESS> <MAXSUPPRESS>]]
no bgp dampening [<HALFLIFE> <REUSE> <SUPPRESS> <MAXSUPPRESS>]
```

### no bgp default ipv4-unicast
- mode: `config`
```config
no bgp default ipv4-unicast
bgp default ipv4-unicast
```

### command_18
- mode: `config`
```config
bgp default local-preference <LOCAL-PREFERENCE値 >
no bgp default local-preference [<LOCAL-PREFERENCE値 >]
```

### bgp deterministic-med
- mode: `config`
```config
bgp deterministic-med
no bgp deterministic-med
```

### bgp dynamic-policy-apply
- mode: `config`
```config
bgp dynamic-policy-apply
no bgp dynamic-policy-apply
```

### bgp enforce-first-as
- mode: `config`
```config
bgp enforce-first-as
no bgp enforce-first-as
```

### no bgp fast-external-failover
- mode: `config`
```config
no bgp fast-external-failover
bgp fast-external-failover
```

### command_23
- mode: `config`
```config
bgp listen range < ネットワークアドレス > peer-group <peer-group名 >
no bgp listen range < ネットワークアドレス > [peer-group <peer-group 名>]
```

### bgp log-neighbor-changes
- mode: `config`
```config
bgp log-neighbor-changes
no bgp log-neighbor-changes
```

### bgp log-update-error
- mode: `config`
```config
bgp log-update-error
no bgp log-update-error
```

### bgp multi-path [relax]
- mode: `config`
```config
bgp multi-path [relax]
no bgp multi-path [relax]
```

### bgp network import-check
- mode: `config`
```config
bgp network import-check
no bgp network import-check
```

### bgp nexthop-validation-timer <wait-time値>
- mode: `config`
```config
bgp nexthop-validation-timer <wait-time値>
no bgp nexthop-validation-timer [<wait-time値>]
```

### bgp router-id < ルータ ID>
- mode: `config`
```config
bgp router-id < ルータ ID>
no bgp router-id [< ルータ ID>]
```

### no bgp lookup default-information
- mode: `config`
```config
no bgp lookup default-information
bgp lookup default-information
```

