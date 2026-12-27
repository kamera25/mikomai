---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: probes-nec_ix-crm_ver10_11_1_2-net_monitor_p02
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
- event
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# NEC UNIVERGE IX Active Probes (Ping / Traceroute) / 17. ネットワークモニタ編 [2/3] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 17. ネットワークモニタ編 [2/3]

## コマンドテンプレート
### event SEQ [ sub SUB-SEQ ] always {normal |
- mode: `config`
```config
event SEQ [ sub SUB-SEQ ] always {normal |
stand}
no event SEQ [ sub SUB-SEQ ]
```

### event SEQ [sub SUB-SEQ] interface-down
- mode: `config`
```config
event SEQ [sub SUB-SEQ] interface-down
INTERFACE
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] interface-up
- mode: `config`
```config
event SEQ [sub SUB-SEQ] interface-up
INTERFACE
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] [vrf VRFNAME]
- mode: `config`
```config
event SEQ [sub SUB-SEQ] [vrf VRFNAME]
ip reach-host ADDRESS [INTERFACE
```

### event SEQ [sub SUB-SEQ] ip vr-active VRID
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ip vr-active VRID
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] ip vr-inactive VRID
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ip vr-inactive VRID
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] ipv6 reach-host
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ipv6 reach-host
ADDRESS INTERFACE
```

### event SEQ [sub SUB-SEQ] ipv6 reach-route
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ipv6 reach-route
ADDRESS/PREFIXLEN
```

### event SEQ [sub SUB-SEQ] ipv6 unreach-host
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ipv6 unreach-host
ADDRESS INTERFACE
```

### event SEQ [sub SUB-SEQ] ipv6 unreach-route
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ipv6 unreach-route
ADDRESS/PREFIXLEN
```

### event SEQ [sub SUB-SEQ] ngn unreach-host
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ngn unreach-host
PHONE-NUMBER
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] ngn unreach-server
- mode: `config`
```config
event SEQ [sub SUB-SEQ] ngn unreach-server
PHONE-NUMBER
no event SEQ [sub SUB-SEQ]
```

### event SEQ [sub SUB-SEQ] watch-group-status
- mode: `config`
```config
event SEQ [sub SUB-SEQ] watch-group-status
WATCH-GROUP-NAME WATCH-SEQ
{normal | stand}
no event SEQ [sub SUB-SEQ]
```

### network-monitor WATCH-GROUP-NAME
- mode: `config`
```config
network-monitor WATCH-GROUP-NAME
directed-response
no network-monitor WATCH-GROUP-NAME
directed-response
```

### network-monitor WATCH-GROUP-NAME enable
- mode: `config`
```config
network-monitor WATCH-GROUP-NAME enable
no network-monitor WATCH-GROUP-NAME
```

### probe-counter restorer RESTORE-COUNT
- mode: `config`
```config
probe-counter restorer RESTORE-COUNT
```

### probe-counter variance VARIANCE-COUNT
- mode: `config`
```config
probe-counter variance VARIANCE-COUNT
```

### probe-counter watch WATCH-COUNT
- mode: `config`
```config
probe-counter watch WATCH-COUNT
no probe-counter watch
```

### probe-mode passive event SEQ [sub SUB-SEQ]
- mode: `config`
```config
probe-mode passive event SEQ [sub SUB-SEQ]
no probe-mode passive event SEQ
```

### probe-mode traffic event SEQ [sub SUB-SEQ]
- mode: `config`
```config
probe-mode traffic event SEQ [sub SUB-SEQ]
no probe-mode traffic event SEQ [sub SUB-SEQ]
```

### probe-size DATA-SIZE
- mode: `config`
```config
probe-size DATA-SIZE
no probe-size
```

### probe-timer restorer { RESTORE-WATCH-INT |
- mode: `config`
```config
probe-timer restorer { RESTORE-WATCH-INT |
msec RESTORE-WATCH-INT-MSEC }
no probe-timer restorer
```

### probe-timer variance { VARIANCE-WATCH-INT |
- mode: `config`
```config
probe-timer variance { VARIANCE-WATCH-INT |
msec VARIANCE-WATCH-INT-MSEC }
no probe-timer variance
```

### probe-timer wait { WAIT-TIME | msec WAIT-
- mode: `config`
```config
probe-timer wait { WAIT-TIME | msec WAIT-
TIME-MSEC }
no probe-timer wait
```

### suppress { variance | restoration } period
- mode: `config`
```config
suppress { variance | restoration } period
PERIOD count COUNT
suppress-time { SUPPRESS-TIME | infinity }
no suppress
```

