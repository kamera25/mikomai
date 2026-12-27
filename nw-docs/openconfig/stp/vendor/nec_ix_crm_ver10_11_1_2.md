---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: stp-nec_ix-crm_ver10_11_1_2
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: stp
category: configuration
command_type: configure
openconfig_paths:
- /stp
yang_modules:
- stp/openconfig-spanning-tree-types.yang
- stp/openconfig-spanning-tree.yang
parent_index: openconfig/stp/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- stp
- nec_ix
- rstp
- mstp
- spanning-tree
- bpdu
- root bridge
- nec
- univerge
- spanning
- tree
- protocol
- crm
- ver10
- loop-detection
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: stp | Mode: repo]
[OpenConfig: /stp]
[ParentIndex: openconfig/stp/INDEX.md]

# NEC UNIVERGE IX Spanning Tree Protocol (STP) (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Spanning Tree Protocol (STP) (/stp)
- 抽出コマンドテンプレート数: 8, 制約ルール数: 0

## コマンドテンプレート
### loop-detection action { shutdown | none}
- mode: `config`
```config
loop-detection action { shutdown | none}
```

### loop-detection enable
- mode: `config`
```config
loop-detection enable
no loop-detection enable
```

### loop-detection interval-time INTERVAL-TIME
- mode: `config`
```config
loop-detection interval-time INTERVAL-TIME
no loop-detection interval-time
```

### loop-detection restore
- mode: `config`
```config
loop-detection restore
```

### loop-detection threshold COUNT
- mode: `config`
```config
loop-detection threshold COUNT
no loop-detection threshold
```

### loop-detection window-size LDF-ID
- mode: `config`
```config
loop-detection window-size LDF-ID
no loop-detection window-size
```

### show loop-detection information [detail]
- mode: `exec`
```config
show loop-detection information [detail]
```

### clear loop-detection information
- mode: `config`
```config
clear loop-detection information
```

