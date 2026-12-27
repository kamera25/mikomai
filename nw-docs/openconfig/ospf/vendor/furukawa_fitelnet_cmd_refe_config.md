---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: ospf-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: ospf
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/protocols/protocol/ospfv2
yang_modules:
- ospf/openconfig-ospf-area-interface.yang
- ospf/openconfig-ospf-area.yang
- ospf/openconfig-ospf-common.yang
- ospf/openconfig-ospf-global.yang
- ospf/openconfig-ospf-policy.yang
parent_index: openconfig/ospf/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- ospf
- furukawa_fitelnet
- ospfv2
- ospfv3
- area
- router-id
- lsa
- furukawa
- fitelnet
- cmd
- refe
- config
- router
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: ospf | Mode: repo]
[OpenConfig: /network-instances/network-instance/protocols/protocol/ospfv2]
[ParentIndex: openconfig/ospf/INDEX.md]

# Furukawa Fitelnet OSPFv2 / OSPFv3 (cmd refe config)

## 共通概念
- OpenConfig領域: OSPFv2 / OSPFv3 (/network-instances/network-instance/protocols/protocol/ospfv2)
- 抽出コマンドテンプレート数: 14, 制約ルール数: 0

## コマンドテンプレート
### router ospf < インスタンス番号>
- mode: `config-router`
```config
router ospf < インスタンス番号>
no router ospf < インスタンス番号 >
```

### ospf abr-type <ABR タイプ >
- mode: `config`
```config
ospf abr-type <ABR タイプ >
no ospf abr-type <ABR タイプ >
```

### ospf restart helper max-grace-period <許容値>
- mode: `config`
```config
ospf restart helper max-grace-period <許容値>
no ospf restart helper max-grace-period [<許容値>]
```

### command_4
- mode: `config`
```config
ospf restart helper policy {never | only-reload | only-upgrade}
no ospf restart helper policy [{never | only-reload | only-upgrade}]
```

### ipv6 ospf cost < コスト値>
- mode: `config`
```config
ipv6 ospf cost < コスト値>
no ipv6 ospf cost
```

### ipv6 ospf dead-interval <dead-interval値>
- mode: `config`
```config
ipv6 ospf dead-interval <dead-interval値>
no ipv6 ospf dead-interval
```

### ipv6 ospf display route single-line
- mode: `config`
```config
ipv6 ospf display route single-line
```

### ipv6 ospf hello-interval <送信間隔>
- mode: `config`
```config
ipv6 ospf hello-interval <送信間隔>
no ipv6 ospf hello-interval
```

### ipv6 ospf mtu <MTU長>
- mode: `config`
```config
ipv6 ospf mtu <MTU長>
no ipv6 ospf mtu
```

### ipv6 ospf priority <優先度>
- mode: `config`
```config
ipv6 ospf priority <優先度>
no ipv6 ospf priority
```

### ipv6 ospf retransmit-interval <再送間隔 >
- mode: `config`
```config
ipv6 ospf retransmit-interval <再送間隔 >
no ipv6 ospf retransmit-interval
```

### ipv6 ospf transmit-delay <遅延時間>
- mode: `config`
```config
ipv6 ospf transmit-delay <遅延時間>
no ipv6 ospf transmit-delay
```

### ipv6 router ospf area < エリア ID>
- mode: `config-router`
```config
ipv6 router ospf area < エリア ID>
no ipv6 router ospf area < エリア ID>
```

### command_14
- mode: `config-router`
```config
router ospf-vrf <VRF名 > < インスタンス番号> daemon-id < プロセス番号>
no router ospf-vrf <VRF名> < インスタンス番号 > daemon-id < プロセス番号 >
```

