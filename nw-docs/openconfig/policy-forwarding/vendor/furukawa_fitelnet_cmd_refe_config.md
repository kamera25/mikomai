---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: policy-forwarding-furukawa_fitelnet-cmd_refe_config
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221
domain: policy-forwarding
category: configuration
command_type: configure
openconfig_paths:
- /network-instances/network-instance/policy-forwarding
yang_modules:
- policy-forwarding/openconfig-pf-forwarding-policies.yang
- policy-forwarding/openconfig-pf-interfaces.yang
- policy-forwarding/openconfig-pf-path-groups.yang
- policy-forwarding/openconfig-pf-srte.yang
- policy-forwarding/openconfig-policy-forwarding.yang
parent_index: openconfig/policy-forwarding/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 63f7b420a60fda8c6c4cf01295da717277b7cbd20e401018d8d81ef97b77c67a
keywords:
- policy-forwarding
- furukawa_fitelnet
- pbr
- policy-based routing
- srte
- ポリシーベース
- furukawa
- fitelnet
- policy-based
- forwarding
- cmd
- refe
- config
- policy-route
- local
- policy-route-map
- class
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: policy-forwarding | Mode: repo]
[OpenConfig: /network-instances/network-instance/policy-forwarding]
[ParentIndex: openconfig/policy-forwarding/INDEX.md]

# Furukawa Fitelnet Policy-Based Forwarding (PBR) (cmd refe config)

## 共通概念
- OpenConfig領域: Policy-Based Forwarding (PBR) (/network-instances/network-instance/policy-forwarding)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0

## コマンドテンプレート
### policy-route input < ポリシールートマップ名>
- mode: `config`
```config
policy-route input < ポリシールートマップ名>
no policy-route input < ポリシールートマップ名 >
```

### local [vrf <VRF名>] policy-route < ポリシールートマップ名 >
- mode: `config`
```config
local [vrf <VRF名>] policy-route < ポリシールートマップ名 >
no local [vrf <VRF名 >] policy-route < ポリシールートマップ名>
927
```

### policy-route-map < ポリシールートマップ名 >
- mode: `config`
```config
policy-route-map < ポリシールートマップ名 >
no policy-route-map < ポリシールートマップ名>
```

### class <class-map名 >
- mode: `config`
```config
class <class-map名 >
no class <class-map名>
```

### search-sequence <検索優先度>
- mode: `config`
```config
search-sequence <検索優先度>
no search-sequence [<検索優先度 >]
```

### count
- mode: `config`
```config
count
no count
930
```

### command_7
- mode: `config`
```config
action {nexthop [{vrf | external-vrf} <VRF名>] {<IPv4 アドレス > | <IPv6 アドレス > [port-channel < ポートチャネル番
```

### command_8
- mode: `config`
```config
watch [vrf <VRF名 >] <監視先 IP アドレス > [source {< 送信元インタフェース > < 送信元インタフェース番号> | <
```

