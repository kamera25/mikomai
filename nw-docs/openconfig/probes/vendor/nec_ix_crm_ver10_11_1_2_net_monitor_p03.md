---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-nec_ix-crm_ver10_11_1_2-net_monitor_p03
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: probes
category: operational
command_type: configure
openconfig_paths:
- /probes
yang_modules:
- probes/openconfig-probes-types.yang
- probes/openconfig-probes.yang
parent_index: openconfig/probes/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- probes
- nec_ix
- probe
- ping
- traceroute
- sla
- 疎通確認
- 疎通試験
- nec
- univerge
- active
- ネットワークモニタ編
- crm
- ver10
- watch-group
- show
- clear
- name]
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# NEC UNIVERGE IX Active Probes (Ping / Traceroute) / 17. ネットワークモニタ編 [3/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0
- 章: 17. ネットワークモニタ編 [3/3]

## コマンドテンプレート
### watch-group WATCH-GROUP-NAME [SEQ]
- mode: `config`
```config
watch-group WATCH-GROUP-NAME [SEQ]
no watch-group WATCH-GROUP-NAME [SEQ]
```

### show watch-group [WATCH-GROUP-NAME
- mode: `exec`
```config
show watch-group [WATCH-GROUP-NAME
```

### clear watch-group session [WATCH-GROUP-
- mode: `config`
```config
clear watch-group session [WATCH-GROUP-
NAME]
```

### NAME]
- mode: `config`
```config
NAME]
clear watch-group statistics [WATCH-GROUP-
```

