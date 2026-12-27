---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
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
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- probes
- yamaha
- probe
- ping
- traceroute
- sla
- 疎通確認
- 疎通試験
- rtx
- active
- cmdref
- ip
- show
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# Yamaha RTX Active Probes (Ping / Traceroute) (cmdref)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 4, 制約ルール数: 0

## コマンドテンプレート
### ip stealth all
- mode: `admin_config`
```config
ip stealth all
ip stealth interface [interface...]
no ip stealth [...]
```

### show status heartbeat2
- mode: `exec`
```config
show status heartbeat2
show status heartbeat2 id recv_id
show status heartbeat2 name string
```

### show diagnosis config port map
- mode: `exec`
```config
show diagnosis config port map
```

### show diagnosis config port access
- mode: `exec`
```config
show diagnosis config port access
```

