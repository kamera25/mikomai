---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: sampling-furukawa_fitelnet-cmd_refe_ope
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 F221 FX201
domain: sampling
category: operational
command_type: configure
openconfig_paths:
- /sampling
yang_modules:
- sampling/openconfig-sampling-sflow.yang
- sampling/openconfig-sampling.yang
parent_index: openconfig/sampling/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: 9b1253b50f46ac8ab5bd8d603424fb29c41d8dc37d6bbd358f900e9985234ef0
keywords:
- sampling
- furukawa_fitelnet
- sflow
- netflow
- サンプリング
- furukawa
- fitelnet
- traffic
- cmd
- refe
- ope
- show
- interface
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: sampling | Mode: repo]
[OpenConfig: /sampling]
[ParentIndex: openconfig/sampling/INDEX.md]

# Furukawa Fitelnet Traffic Sampling (sFlow) (cmd refe ope)

## 共通概念
- OpenConfig領域: Traffic Sampling (sFlow) (/sampling)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0

## コマンドテンプレート
### show sflow statistics
- mode: `exec`
```config
show sflow statistics
```

### command_2
- mode: `exec`
```config
show sflow traffic {input|output} interface < インタフェース > ip last <時間> [all]
```

### Interface lan Input
- mode: `config-if`
```config
Interface lan Input
```

### Interface lan Output
- mode: `config-if`
```config
Interface lan Output
```

### command_5
- mode: `exec`
```config
show sflow app traffic {input|output} interface < インタフェース > [all]
```

### show packet capture configuration
- mode: `exec`
```config
show packet capture configuration
```

### show packet capture [core] [verbose]
- mode: `exec`
```config
show packet capture [core] [verbose]
```

### save ok?[y/N]:yes
- mode: `config`
```config
save ok?[y/N]:yes
```

