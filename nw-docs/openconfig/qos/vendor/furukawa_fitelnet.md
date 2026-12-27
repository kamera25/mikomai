---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: qos-furukawa_fitelnet
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201 FX310
domain: qos
category: configuration
command_type: ir_reference
openconfig_paths:
- /qos
- /qos/interfaces/interface
yang_modules:
- qos/openconfig-qos.yang
- qos/openconfig-qos-interfaces.yang
- qos/openconfig-qos-elements.yang
parent_index: openconfig/qos/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- qos
- cos
- class-map
- policy-map
- service-policy
- queue
- dscp
- bandwidth
- police
- shape
- traffic-manager
- gigaethernet
- gi
- 帯域制御
- 優先制御
- キュー
- furukawa_fitelnet
- f220
parameters:
- name: interface_num
  type: string
  required: true
  pattern: ^\d+/\d+$
  example: 1/1
- name: class_map_name
  type: string
  required: true
  example: class-map-A
- name: policy_map_name
  type: string
  required: true
  example: policy-map-A
- name: direction
  type: string
  required: true
  example: output
constraints:
- id: fitelnet-qos-ifnum-pattern
  kind: param_pattern
  severity: error
  when: interface\s+GigaEthernet\s+([^\s.]+)
  target: ^\d+/\d+$
  reason: GigaEthernet の物理ポート番号は スラッシュ形式(例 1/1) で指定すること
- id: fitelnet-service-policy-requires-policy-map
  kind: requires
  severity: warning
  when: service-policy\s+(?:input|output)\s+\S+
  target: policy-map\s+\S+
  reason: service-policy で参照する policy-map を事前に定義すること
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: qos | Mode: repo]
[OpenConfig: /qos, /qos/interfaces/interface]
[ParentIndex: openconfig/qos/INDEX.md]

# furukawa_fitelnet — QoS / CoS インターフェース設定 IR (F220 / F221)

## 共通概念
- 物理ポート（例: `gi 1/1` = `GigaEthernet 1/1`）への QoS 設定は 3 段階で実施
- (1) `class-map` で対象パケット条件（`match ip dscp` 等）を定義
- (2) `policy-map` でクラス別のキュー・帯域制御・DSCP マーキング等を定義
- (3) `interface GigaEthernet <num>` 配下で `service-policy {input | output} <policy-map名>` を適用
- ポート単位のシェーピングやキュー比率制御は `traffic-manager network` で `port profile` / `port scheduler` を併用

## パラメータ制約
- `interface_num`: type=string, required, pattern=`^\d+/\d+$`, example=`1/1`
- `class_map_name`: type=string, required, example=`class-map-A`
- `policy_map_name`: type=string, required, example=`policy-map-A`
- `direction`: type=string, required, example=`output` (`input` または `output`)

## 制約ルール (IR Validation)
- [error] `fitelnet-qos-ifnum-pattern` (param_pattern): when `interface\s+GigaEthernet\s+([^\s.]+)` -> `^\d+/\d+$` — GigaEthernet の物理ポート番号は スラッシュ形式(例 1/1) で指定すること
- [warning] `fitelnet-service-policy-requires-policy-map` (requires): when `service-policy\s+(?:input|output)\s+\S+` -> `policy-map\s+\S+` — service-policy で参照する policy-map を事前に定義すること

## コマンドテンプレート
### 1. Classifier (class-map) の定義
- mode: `config`
```config
class-map {{class_map_name}}
 match ip dscp {{dscp_value}}
 exit
```

### 2. Policy-Map (優先キュー / 帯域制御) の定義
- mode: `config`
```config
policy-map {{policy_map_name}}
 class {{class_map_name}}
  queue express
  exit
 exit
```

### 3. 物理インターフェース (GigaEthernet / gi) への QoS 適用
- mode: `config-if`
```config
interface GigaEthernet {{interface_num}}
 service-policy {{direction}} {{policy_map_name}}
 exit
```

### 4. (任意) 出力ポートのシェーピング設定 (traffic-manager)
- mode: `config`
```config
traffic-manager network
 port profile {{port_profile_name}}
  shape pir {{shaping_rate}}
  exit
 port scheduler GigaEthernet {{interface_num}} {{port_profile_name}}
 exit
```
