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
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: probes | Mode: repo]
[OpenConfig: /probes]
[ParentIndex: openconfig/probes/INDEX.md]

# Yamaha RTX Active Probes (Ping / Traceroute) (cmdref)

## 共通概念
- OpenConfig領域: Active Probes (Ping / Traceroute) (/probes)
- 抽出コマンドテンプレート数: 48, 制約ルール数: 0

## コマンドテンプレート
### ip icmp echo-reply send send
- mode: `admin_config`
```config
ip icmp echo-reply send send
no ip icmp echo-reply send [send]
```

### ip icmp echo-reply send-only-linkup send
- mode: `admin_config`
```config
ip icmp echo-reply send-only-linkup send
no ip icmp echo-reply send-only-linkup [send]
```

### ip icmp mask-reply send send
- mode: `admin_config`
```config
ip icmp mask-reply send send
no ip icmp mask-reply send [send]
```

### ip icmp parameter-problem send send
- mode: `admin_config`
```config
ip icmp parameter-problem send send
no ip icmp parameter-problem send [send]
```

### ip icmp redirect send send
- mode: `admin_config`
```config
ip icmp redirect send send
no ip icmp redirect send [send]
```

### ip icmp redirect receive action
- mode: `admin_config`
```config
ip icmp redirect receive action
no ip icmp redirect receive [action]
```

### ip icmp time-exceeded send send [rebound=sw]
- mode: `admin_config`
```config
ip icmp time-exceeded send send [rebound=sw]
no ip icmp time-exceeded send [send rebound=sw]
```

### ip icmp timestamp-reply send send
- mode: `admin_config`
```config
ip icmp timestamp-reply send send
no ip icmp timestamp-reply send [send]
```

### ip icmp unreachable send send [rebound=sw]
- mode: `admin_config`
```config
ip icmp unreachable send send [rebound=sw]
no ip icmp unreachable send [send rebound=sw]
```

### ip icmp error-decrypted-ipsec send switch
- mode: `admin_config`
```config
ip icmp error-decrypted-ipsec send switch
no ip icmp error-decrypted-ipsec send [switch]
```

### ip icmp log log
- mode: `admin_config`
```config
ip icmp log log
no ip icmp log [log]
```

### ip stealth all
- mode: `admin_config`
```config
ip stealth all
ip stealth interface [interface...]
no ip stealth [...]
```

### command_13
- mode: `admin_config`
```config
ip interface arp mtu discovery sw [minimum=min_mtu]
no ip interface arp mtu discovery [sw [minimum=min_mtu]]
```

### ip icmp unreachable-for-truncated send send
- mode: `admin_config`
```config
ip icmp unreachable-for-truncated send send
```

### ipv6 icmp echo-reply send send
- mode: `admin_config`
```config
ipv6 icmp echo-reply send send
no ipv6 icmp echo-reply send [send]
```

### ipv6 icmp echo-reply send-only-linkup send
- mode: `admin_config`
```config
ipv6 icmp echo-reply send-only-linkup send
no ipv6 icmp echo-reply send-only-linkup [send]
```

### ipv6 icmp parameter-problem send send
- mode: `admin_config`
```config
ipv6 icmp parameter-problem send send
no ipv6 icmp parameter-problem send [send]
```

### ipv6 icmp redirect send send
- mode: `admin_config`
```config
ipv6 icmp redirect send send
no ipv6 icmp redirect send [send]
```

### ipv6 icmp redirect receive action
- mode: `admin_config`
```config
ipv6 icmp redirect receive action
no ipv6 icmp redirect receive [action]
```

### ipv6 icmp time-exceeded send send [rebound=sw]
- mode: `admin_config`
```config
ipv6 icmp time-exceeded send send [rebound=sw]
no ipv6 icmp time-exceeded send [send rebound=sw]
```

### ipv6 icmp unreachable send send [rebound=sw]
- mode: `admin_config`
```config
ipv6 icmp unreachable send send [rebound=sw]
```

### ipv6 icmp log log
- mode: `admin_config`
```config
ipv6 icmp log log
no ipv6 icmp log [log]
```

### ipv6 icmp packet-too-big send send
- mode: `admin_config`
```config
ipv6 icmp packet-too-big send send
no ipv6 icmp packet-too-big send [send]
```

### ipv6 icmp error-decrypted-ipsec send switch
- mode: `admin_config`
```config
ipv6 icmp error-decrypted-ipsec send switch
no ipv6 icmp error-decrypted-ipsec send [switch]
```

### ipv6 stealth all
- mode: `admin_config`
```config
ipv6 stealth all
ipv6 stealth interface [interface...]
no ipv6 stealth [...]
```

### ipv6 icmp packet-too-big-for-truncated send send
- mode: `admin_config`
```config
ipv6 icmp packet-too-big-for-truncated send send
no ipv6 icmp packet-too-big-for-truncated send [send]
```

### heartbeat pre-shared-key key
- mode: `admin_config`
```config
heartbeat pre-shared-key key
no heartbeat pre-shared-key
```

### heartbeat receive switch [option=value ...]
- mode: `admin_config`
```config
heartbeat receive switch [option=value ...]
no heartbeat receive [switch]
```

### heartbeat send dest_addr [log=switch]
- mode: `admin_config`
```config
heartbeat send dest_addr [log=switch]
```

### heartbeat2 myname name
- mode: `admin_config`
```config
heartbeat2 myname name
no heartbeat2 myname
```

### command_31
- mode: `admin_config`
```config
heartbeat2 transmit trans_id [crypto crypto_key] auth auth_key dest_addr ...
no heartbeat2 transmit trans_id
```

### command_32
- mode: `admin_config`
```config
heartbeat2 transmit enable [one-shot] trans_id_list
no heartbeat2 transmit enable
```

### heartbeat2 transmit interval time
- mode: `admin_config`
```config
heartbeat2 transmit interval time
heartbeat2 transmit interval trans_id time
no heartbeat2 transmit interval [time]
no heartbeat2 transmit interval trans_id time
```

### heartbeat2 transmit log [trans_id] sw
- mode: `admin_config`
```config
heartbeat2 transmit log [trans_id] sw
no heartbeat2 transmit log [trans_id]
```

### command_35
- mode: `admin_config`
```config
heartbeat2 receive recv_id [crypto crypto_key] auth auth_key
no heartbeat2 receive recv_id
```

### heartbeat2 receive enable recv_id_list
- mode: `admin_config`
```config
heartbeat2 receive enable recv_id_list
no heartbeat2 receive enable
```

### heartbeat2 receive monitor time
- mode: `admin_config`
```config
heartbeat2 receive monitor time
heartbeat2 receive monitor recv_id time
no heartbeat2 receive monitor [time]
no heartbeat2 receive monitor recv_id time
```

### heartbeat2 receive log [recv_id] sw
- mode: `admin_config`
```config
heartbeat2 receive log [recv_id] sw
no heartbeat2 receive log [recv_id]
```

### heartbeat2 receive record limit num
- mode: `admin_config`
```config
heartbeat2 receive record limit num
no heartbeat2 receive record limit
```

### show status heartbeat2
- mode: `exec`
```config
show status heartbeat2
show status heartbeat2 id recv_id
show status heartbeat2 name string
```

### clear heartbeat2
- mode: `admin_config`
```config
clear heartbeat2
clear heartbeat2 id recv_id
clear heartbeat2 name string
```

### command_42
- mode: `admin_config`
```config
diagnose config port map interface protocol [src_addr [src_port]] dst_addr
```

### command_43
- mode: `admin_config`
```config
diagnose config port access interface [protocol] dst_addr dst_port
```

### diagnosis config port max-detect num
- mode: `admin_config`
```config
diagnosis config port max-detect num
```

### diagnosis config port history-num num
- mode: `admin_config`
```config
diagnosis config port history-num num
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

### clear diagnosis config port
- mode: `admin_config`
```config
clear diagnosis config port
```

