---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: bfd-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: bfd
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/bfd
yang_modules:
- bfd/openconfig-bfd.yang
parent_index: openconfig/bfd/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- bfd
- furukawa_fitelnet
- bidirectional forwarding
- 障害検知
- 高速検知
- furukawa
- fitelnet
- bidirectional
- forwarding
- detection
- cmd
- refe
- config
- ip
- ipv6
- no
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: bfd | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/bfd]
[ParentIndex: openconfig/bfd/INDEX.md]

# Furukawa Fitelnet Bidirectional Forwarding Detection (BFD) (cmd refe config)

## 共通概念
- OpenConfig領域: Bidirectional Forwarding Detection (BFD) (/network-instances/network-instance/protocols/protocol/bfd)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0

## コマンドテンプレート
### command_1
- mode: `config`
```config
ip route < ネットワークアドレス > < ネットマスク > <Next-hop> bfd-map <bfd-map 名 > [<ディスタンス値>]
no ip route < ネットワークアドレス > < ネットマスク > <Next-hop> bfd-map <bfd-map 名 > [<ディスタンス値 >]
```

### command_2
- mode: `config`
```config
ipv6 route < ネットワークアドレス >/< プレフィックス長 > <Next-hop> bfd-map <bfd-map名> [< ディスタンス値>]
no ipv6 route <ネットワークアドレス> <プレフィックス長> <Next-hop> bfd-map <bfd-map名> [<ディスタンス値>]
```

### command_3
- mode: `config`
```config
ip route vrf <VRF名 > < ネットワークアドレス > < ネットマスク > <Next-hop> bfd-map <bfd-map 名 > [< ディスタン
```

### command_4
- mode: `config`
```config
no ip route vrf <VRF名 > < ネットワークアドレス > < ネットマスク > <Next-hop> bfd-map <bfd-map 名 > [<ディス
```

### command_5
- mode: `config`
```config
ipv6 route vrf <VRF名 > < ネットワークアドレス > < プレフィックス長 > <Next-hop> bfd-map <bfd-map 名 > [< ディ
```

### command_6
- mode: `config`
```config
no ipv6 route vrf <VRF名 > < ネットワークアドレス > < プレフィックス長> <Next-hop> bfd-map <bfd-map 名 > [<
```

### ipv6 ospf bfd {disable | bfd-map <bfd-map名 >}
- mode: `config`
```config
ipv6 ospf bfd {disable | bfd-map <bfd-map名 >}
no ipv6 ospf bfd {disable | bfd-map <bfd-map名>}
```

### bfd all-interface bfd-map <bfd-map名>
- mode: `config-if`
```config
bfd all-interface bfd-map <bfd-map名>
no bfd all-interface bfd-map <bfd-map名 >
```

