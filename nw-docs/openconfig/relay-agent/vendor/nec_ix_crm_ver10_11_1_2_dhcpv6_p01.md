---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: relay-agent-nec_ix-crm_ver10_11_1_2-dhcpv6_p01
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: relay-agent
category: configuration
command_type: configure
openconfig_paths:
- /relay-agent
yang_modules:
- relay-agent/openconfig-relay-agent.yang
parent_index: openconfig/relay-agent/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- relay-agent
- nec_ix
- dhcp
- relay
- ip helper-address
- helper-address
- dhcprelay
- リレー
- nec
- univerge
- agent
- dhcpv6
- crm
- ver10
- ipv6
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: relay-agent | Mode: repo]
[OpenConfig: /relay-agent]
[ParentIndex: openconfig/relay-agent/INDEX.md]

# NEC UNIVERGE IX DHCP Relay Agent / DHCPv6 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: DHCP Relay Agent (/relay-agent)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: DHCPv6 [1/2]

## コマンドテンプレート
### ipv6 dhcp client PROFILE-NAME
- mode: `config`
```config
ipv6 dhcp client PROFILE-NAME
no ipv6 dhcp client [PROFILE-NAME]
```

### ipv6 dhcp client-profile PROFILE-NAME
- mode: `config`
```config
ipv6 dhcp client-profile PROFILE-NAME
no ipv6 dhcp client-profile PROFILE-NAME
```

### ipv6 dhcp code {ia-pd OPTION_IA_PD
- mode: `config`
```config
ipv6 dhcp code {ia-pd OPTION_IA_PD
| iaprefix OPTION_IAPREFIX
| dns-servers OPTION_DNS_ SERVERS
| domain-search-list
OPTION_DOMAIN_SEARCH_LIST
| ntp-servers OPTION_NTP_SERVERS}
```

### ipv6 dhcp duid-list {DUID-NAME DUID-DATA |
- mode: `config`
```config
ipv6 dhcp duid-list {DUID-NAME DUID-DATA |
duid-llt [DUID-DATA]}
no ipv6 dhcp duid-list DUID-NAME [DUID-DATA]
```

### ipv6 dhcp enable
- mode: `config`
```config
ipv6 dhcp enable
no ipv6 dhcp enable
```

### ipv6 dhcp server PROFILE-NAME
- mode: `config`
```config
ipv6 dhcp server PROFILE-NAME
no ipv6 dhcp server [PROFILE-NAME]
```

### ipv6 dhcp server-profile PROFILE-NAME
- mode: `config`
```config
ipv6 dhcp server-profile PROFILE-NAME
no ipv6 dhcp server-profile PROFILE-NAME
```

### auto-default
- mode: `config`
```config
auto-default
no auto-default
```

### auto-static
- mode: `config`
```config
auto-static
no auto-static
```

### client-identifier DUID-NAME
- mode: `config`
```config
client-identifier DUID-NAME
no client-identifier [DUID-NAME]
```

### dns-server {DNS-SERVER | autoconfig | dhcp}
- mode: `config`
```config
dns-server {DNS-SERVER | autoconfig | dhcp}
no dns-server {DNS-SERVER | autoconfig |
dhcp}
```

### ia-option {ia-pd [T1 [T2]] | prefixdel}
- mode: `config`
```config
ia-option {ia-pd [T1 [T2]] | prefixdel}
no ia-option {ia-pd [T1 [T2]]| prefixdel}
```

### ia-pd prefix PREFIX/PREFIX-LEN nla-length
- mode: `config`
```config
ia-pd prefix PREFIX/PREFIX-LEN nla-length
NLA-LENGTH [life-time VALID-LIFETIME
PREFERRED-LIFETIME]
no ia-pd prefix PREFIX/PREFIX-LEN [nla-length
NLA-LENGTH] [life-time VALID-LIFETIME
PREFERRED-LIFETIME]
```

### ia-pd redistribute pool REDIST-POOLNAME
- mode: `config`
```config
ia-pd redistribute pool REDIST-POOLNAME
REDIST-PREFIX/PREFIX-LEN [nla-length
NLA-LENGTH]
no ia-pd redistribute pool REDIST-POOLNAME
REDIST-PREFIX/PREFIX-LEN [nla-length
NLA-LENGTH]
```

### ia-pd redistribute-prefix pool REDIST-
- mode: `config`
```config
ia-pd redistribute-prefix pool REDIST-
POOLNAME
no ia-pd redistribute-prefix pool REDIST-
POOLNAME
```

### ia-pd redistribute-static {LINK-LOCAL | DUID-
- mode: `config`
```config
ia-pd redistribute-static {LINK-LOCAL | DUID-
NAME | LINK-LOCAL DUID-NAME} pool
REDIST-POOLNAME
no ia-pd redistribute-static {LINK-LOCAL | DUID-
NAME | LINK-LOCAL DUID-NAME} pool
REDIST-POOLNAME
```

### ia-pd static {LINK-LOCAL | DUID-NAME
- mode: `config`
```config
ia-pd static {LINK-LOCAL | DUID-NAME
| LINK-LOCAL DUID-NAME} PREFIX/PREFIX-
LEN [life-time VALID-LIFETIME PREFERRED-
LIFETIME]
no ia-pd static {LINK-LOCAL | DUID-NAME
| LINK-LOCAL DUID-NAME} PREFIX/PREFIX-
```

### ia-pd subscriber INTERFACE
- mode: `config`
```config
ia-pd subscriber INTERFACE
```

### information-request
- mode: `config`
```config
information-request
no information-request
```

### ntp-server {NTP-SERVER | dhcp}
- mode: `config`
```config
ntp-server {NTP-SERVER | dhcp}
no ntp-server {NTP-SERVER | dhcp}
```

### command_21
- mode: `config`
```config
option-request {dns-servers | domain-search-list |
ntp-servers}
no option-request {dns-servers | domain-search-
list | ntp-servers}
```

### rapid-commit
- mode: `config`
```config
rapid-commit
no rapid-commit
```

### reconfigure-accept
- mode: `config`
```config
reconfigure-accept
no reconfigure-accept
```

### server-identifier DUID-NAME
- mode: `config`
```config
server-identifier DUID-NAME
no server-identifier [DUID-NAME]
```

### shutdown-delay DELAY-TIME
- mode: `config`
```config
shutdown-delay DELAY-TIME
no shutdown-delay [DELAY-TIME]
```

