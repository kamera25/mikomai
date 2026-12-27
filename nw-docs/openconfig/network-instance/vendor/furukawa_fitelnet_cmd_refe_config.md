---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: network-instance-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: network-instance
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance
yang_modules:
- network-instance/openconfig-evpn-types.yang
- network-instance/openconfig-evpn.yang
- network-instance/openconfig-network-instance-l2.yang
- network-instance/openconfig-network-instance-l3.yang
- network-instance/openconfig-network-instance-policy.yang
parent_index: openconfig/network-instance/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- network-instance
- furukawa_fitelnet
- vrf
- evpn
- vxlan
- bridge
- fdb
- furukawa
- fitelnet
- network
- instances
- cmd
- refe
- config
- ip
- no
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: network-instance | Mode: repo]
[OpenConfig: /network-instances/network-instance]
[ParentIndex: openconfig/network-instance/INDEX.md]

# Furukawa Fitelnet Network Instances (VRF / L2 / L3 / EVPN) (cmd refe config)

## 共通概念
- OpenConfig領域: Network Instances (VRF / L2 / L3 / EVPN) (/network-instances/network-instance)
- 抽出コマンドテンプレート数: 19, 制約ルール数: 0

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### ip vrf <VRF名 >
- mode: `config`
```config
ip vrf <VRF名 >
no ip vrf <VRF名>
```

### command_2
- mode: `config`
```config
ip route vrf <VRF 名 > < ネットワークアドレス > < ネットマスク > < インタフェース名 > < インタフェース番号 >
```

### command_3
- mode: `config`
```config
no ip route vrf <VRF名 > < ネットワークアドレス > < ネットマスク > < インタフェース名 > < インタフェース番号
```

### command_4
- mode: `config`
```config
ip route vrf <VRF名> < ネットワークアドレス > < ネットマスク > <Next-hop> [tag < タグ値 > | event-track < トラッ
```

### command_5
- mode: `config`
```config
no ip route vrf <VRF名> < ネットワークアドレス > < ネットマスク > <Next-hop> [tag <tag 値 > | event-track < トラッ
```

### command_6
- mode: `config`
```config
ip route vrf <VRF 名> < ネットワークアドレス > < ネットマスク > dhcp <DHCP クライアントインタフェース名>
```

### command_7
- mode: `config`
```config
no ip route vrf <VRF 名 > < ネットワークアドレス > < ネットマスク > dhcp <DHCP クライアントインタフェース名
```

### command_8
- mode: `config`
```config
ipv6 route vrf <VRF名> < ネットワークアドレス >/< プレフィックス長> < インタフェース名 > < インタフェー
```

### command_9
- mode: `config`
```config
no ipv6 route vrf <VRF名> < ネットワークアドレス >/< プレフィックス長 > < インタフェース名 > < インタフェー
```

### command_10
- mode: `config`
```config
ipv6 route vrf <VRF名 > < ネットワークアドレス >/< プレフィックス長> <Next-hop> [tag < タグ値 > | event-track <
```

### command_11
- mode: `config`
```config
no ipv6 route vrf <VRF名> < ネットワークアドレス >/< プレフィックス長> <Next-hop> [tag <tag 値> | event-track
```

### ip vrf forwarding <VRF名>
- mode: `config`
```config
ip vrf forwarding <VRF名>
no ip vrf forwarding <VRF名 >
```

### bgp local-as <AS番号>
- mode: `config`
```config
bgp local-as <AS番号>
no bgp local-as [<AS番号>]
```

### description <説明 >
- mode: `config`
```config
description <説明 >
```

### bridge transparent eap
- mode: `config`
```config
bridge transparent eap
no bridge transparent eap
```

### bridge transparent bpdu
- mode: `config`
```config
bridge transparent bpdu
no bridge transparent bpdu
```

### bridge transparent lacp
- mode: `config`
```config
bridge transparent lacp
no bridge transparent lacp
```

### bridge transparent other
- mode: `config`
```config
bridge transparent other
no bridge transparent other
```

### bridge ip adjust-mss <MSS値>
- mode: `config`
```config
bridge ip adjust-mss <MSS値>
no bridge ip adjust-mss [<MSS値 >]
```

