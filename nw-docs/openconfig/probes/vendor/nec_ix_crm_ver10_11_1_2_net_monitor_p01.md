---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-nec_ix-crm_ver10_11_1_2-net_monitor_p01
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
- action
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# NEC UNIVERGE IX Active Probes (Ping / Traceroute) / 17. ネットワークモニタ編 [1/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 17. ネットワークモニタ編 [1/3]

## コマンドテンプレート
### action SEQ command-action-list { restore
- mode: `config`
```config
action SEQ command-action-list { restore
ACTION-LIST | variance ACTION-LIST
```

### action SEQ invoke-watch-group WATCH-
- mode: `config`
```config
action SEQ invoke-watch-group WATCH-
GROUP-NAME [suppress-restoration]
no action SEQ
```

### action SEQ ip decrement-vrrp-priority VRID
- mode: `config`
```config
action SEQ ip decrement-vrrp-priority VRID
PRIORITY [suppress-restoration]
no action SEQ
```

### action SEQ ip resume-policy { INTERFACE |
- mode: `config-if`
```config
action SEQ ip resume-policy { INTERFACE |
local } [route-map-seq ROUTE-MAP-SEQ]
```

### action SEQ [vrf VRFNAME] ip resume-route
- mode: `config`
```config
action SEQ [vrf VRFNAME] ip resume-route
ADDRESS/MASKLEN [NEXTHOP] [suppress-
restoration]
no action SEQ
```

### action SEQ ip resume-vrrp VRID [suppress-
- mode: `config`
```config
action SEQ ip resume-vrrp VRID [suppress-
restoration]
no action SEQ
```

### action SEQ ip shutdown-policy { INTERFACE |
- mode: `config-if`
```config
action SEQ ip shutdown-policy { INTERFACE |
local } [route-map-seq ROUTE-MAP-SEQ]
```

### event SEQ [sub SUB-SEQ] nm mqtt-up
- mode: `config`
```config
event SEQ [sub SUB-SEQ] nm mqtt-up
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] nm mqtt-down
- mode: `config`
```config
event SEQ [sub SUB-SEQ] nm mqtt-down
no event SEQ [sub SUB-SEQ]
```

### action SEQ [vrf VRFNAME] ip shutdown-route
- mode: `config`
```config
action SEQ [vrf VRFNAME] ip shutdown-route
ADDRESS/MASKLEN [NEXTHOP] [suppress-
restoration]
no action SEQ
```

### action SEQ ip shutdown-vrrp VRID [suppress-
- mode: `config`
```config
action SEQ ip shutdown-vrrp VRID [suppress-
restoration]
no action SEQ
```

### action SEQ ipsec clear-sa INTERFACE [policy
- mode: `config-if`
```config
action SEQ ipsec clear-sa INTERFACE [policy
POLICY-NAME] [mode MODE]
```

### action SEQ ipv6 resume-policy { INTERFACE |
- mode: `config-if`
```config
action SEQ ipv6 resume-policy { INTERFACE |
local } [route-map-seq ROUTE-MAP-SEQ]
```

### action SEQ ipv6 resume-route
- mode: `config`
```config
action SEQ ipv6 resume-route
ADDRESS/PREFIXLEN [NEXTHOP]
```

### action SEQ ipv6 shutdown-policy { INTERFACE |
- mode: `config-if`
```config
action SEQ ipv6 shutdown-policy { INTERFACE |
local } [route-map-seq ROUTE-MAP-SEQ]
```

### action SEQ ipv6 shutdown-route
- mode: `config`
```config
action SEQ ipv6 shutdown-route
ADDRESS/PREFIXLEN [NEXTHOP]
```

### action SEQ netmeister-alarm [ severity
- mode: `config`
```config
action SEQ netmeister-alarm [ severity
SEVERITY ] [ description DESCRIPTION ]
no action SEQ
```

### action SEQ netmeister-switch-mode [ primary |
- mode: `config`
```config
action SEQ netmeister-switch-mode [ primary |
standby ] [suppress-restration]
no action SEQ
```

### action SEQ reset-device DEVICE
- mode: `config`
```config
action SEQ reset-device DEVICE
```

### action SEQ resume-interface INTERFACE
- mode: `config-if`
```config
action SEQ resume-interface INTERFACE
```

### action SEQ revoke-watch-group WATCH-
- mode: `config`
```config
action SEQ revoke-watch-group WATCH-
GROUP-NAME [suppress-restoration]
no action SEQ
```

### action SEQ shutdown-device
- mode: `config`
```config
action SEQ shutdown-device
DEVICE [port PORT] [suppress-restoration]
no action SEQ
```

### action SEQ shutdown-dot1x INTERFACE
- mode: `config`
```config
action SEQ shutdown-dot1x INTERFACE
no action SEQ
```

### action SEQ shutdown-interface INTERFACE
- mode: `config-if`
```config
action SEQ shutdown-interface INTERFACE
```

### action SEQ turn-BAK-LED-on
- mode: `config`
```config
action SEQ turn-BAK-LED-on
no action SEQ
```

