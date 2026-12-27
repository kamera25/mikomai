---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: security-yamaha-cmdref
brand: yamaha
os_version: Rev.15
target_model: RTX3510 RTX1300 RTX1220 RTX1210 RTX840 RTX830 vRX
domain: security
category: configuration
command_type: configure
openconfig_paths:
- /security
yang_modules:
- security/openconfig-security-ike.yang
- security/openconfig-security-ipsec.yang
- security/openconfig-security-types.yang
- security/openconfig-security.yang
parent_index: openconfig/security/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: f7653df99b1f89b0a48c945720dfc88d147f2b16965edc30283de93194732060
keywords:
- security
- yamaha
- ipsec
- ike
- ikev2
- vpn
- sa
- tunnel
- rtx
- cmdref
constraints:
- id: security-yamaha-require-1
  kind: requires
  severity: warning
  when: ipsec ike pre\-shared\-key
  reason: Extracted prerequisite constraint in domain 'security'
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/security/INDEX.md]

# Yamaha RTX Security (IKE / IPsec) (cmdref)

## 共通概念
- OpenConfig領域: Security (IKE / IPsec) (/security)
- 抽出コマンドテンプレート数: 80, 制約ルール数: 1

## 制約ルール (IR Validation)
- [warning] `security-yamaha-require-1` (requires): when `ipsec ike pre\-shared\-key` — Extracted prerequisite constraint in domain 'security'

## コマンドテンプレート
### ipsec use use
- mode: `admin_config`
```config
ipsec use use
no ipsec use [use]
```

### ipsec ike version gateway_id version
- mode: `admin_config`
```config
ipsec ike version gateway_id version
no ipsec ike version gateway_id [version]
```

### ipsec ike auth method gateway_id method
- mode: `admin_config`
```config
ipsec ike auth method gateway_id method
no ipsec ike auth method gateway_id [method]
```

### command_4
- mode: `admin_config`
```config
ipsec ike auto received-id-route-add gateway_id switch
no ipsec ike auto received-id-route-add gateway_id [switch]
```

### ipsec ike pre-shared-key gateway_id key
- mode: `admin_config`
```config
ipsec ike pre-shared-key gateway_id key
ipsec ike pre-shared-key gateway_id text text
no ipsec ike pre-shared-key gateway_id [...]
```

### ipsec ike pre-shared-key 1 text himitsu
- mode: `admin_config`
```config
ipsec ike pre-shared-key 1 text himitsu
ipsec ike pre-shared-key 8 0xCDEEEDC0CDEDCD
```

### command_7
- mode: `admin_config`
```config
ipsec ike pki file gateway_id certificate=cert_id [crl=crl_id]
no ipsec ike pki file gateway_id [...]
```

### ipsec ike eap myname gateway_id name password
- mode: `admin_config`
```config
ipsec ike eap myname gateway_id name password
no ipsec ike eap myname gateway_id [...]
```

### ipsec ike eap request gateway_id sw group_id
- mode: `admin_config`
```config
ipsec ike eap request gateway_id sw group_id
no ipsec ike eap request gateway_id [...]
```

### ipsec ike eap send certreq gateway_id switch
- mode: `admin_config`
```config
ipsec ike eap send certreq gateway_id switch
no ipsec ike eap send certreq gateway_id [switch]
```

### ipsec auto refresh [gateway_id] switch
- mode: `admin_config`
```config
ipsec auto refresh [gateway_id] switch
no ipsec auto refresh [gateway_id]
```

### ipsec auto refresh on
- mode: `admin_config`
```config
ipsec auto refresh on
ipsec auto refresh 1 off
```

### ipsec auto refresh 1 on
- mode: `admin_config`
```config
ipsec auto refresh 1 on
```

### ipsec ike negotiate-strictly gateway_id switch
- mode: `admin_config`
```config
ipsec ike negotiate-strictly gateway_id switch
no ipsec ike negotiate-strictly gateway_id
```

### ipsec ike always-on gateway_id switch
- mode: `admin_config`
```config
ipsec ike always-on gateway_id switch
no ipsec ike always-on
```

### ipsec ike retry count interval [max_session]
- mode: `admin_config`
```config
ipsec ike retry count interval [max_session]
no ipsec ike retry [count interval [max_session]]
```

### ipsec ike remote name gateway name [type]
- mode: `admin_config`
```config
ipsec ike remote name gateway name [type]
no ipsec ike remote name gateway [name]
```

### ipsec ike remote address gateway_id ip_address
- mode: `admin_config`
```config
ipsec ike remote address gateway_id ip_address
no ipsec ike remote address gateway_id [ip_address]
```

### ipsec ike remote id gateway_id ip_address[/mask]
- mode: `admin_config`
```config
ipsec ike remote id gateway_id ip_address[/mask]
no ipsec ike remote id gateway_id [ip_address[/mask]]
```

### ipsec ike local name gateway_id name [type]
- mode: `admin_config`
```config
ipsec ike local name gateway_id name [type]
no ipsec ike local name gateway_id [name]
```

### ipsec ike local address gateway_id ip_address
- mode: `admin_config`
```config
ipsec ike local address gateway_id ip_address
ipsec ike local address gateway_id vrrp interface vrid
ipsec ike local address gateway_id ipv6 prefix prefix on interface
ipsec ike local address gateway_id ipcp pp peer_num
no ipsec ike local address gateway_id [ip_address]
```

### ipsec ike local id gateway_id ip_address[/mask]
- mode: `admin_config`
```config
ipsec ike local id gateway_id ip_address[/mask]
no ipsec ike local id gateway_id [ip_address[/mask]]
```

### command_23
- mode: `admin_config`
```config
ipsec ike keepalive use gateway_id switch [down=disconnect] [send-only-new-sa=send]
ipsec ike keepalive use gateway_id switch heartbeat [interval count [upwait]] [down=disconnect] [send-only-new-sa=send]
ipsec ike keepalive use gateway_id switch icmp-echo ip_address [length=length] [interval count [upwait]]
```

### command_24
- mode: `admin_config`
```config
ipsec ike keepalive use gateway_id switch dpd [interval count [upwait]]
ipsec ike keepalive use gateway_id switch rfc4306 [interval count [upwait]]
no ipsec ike keepalive use gateway_id [switch ....]
```

### ipsec ike keepalive log gateway_id log
- mode: `admin_config`
```config
ipsec ike keepalive log gateway_id log
no ipsec ike keepalive log gateway_id [log]
```

### ipsec ike encryption gateway_id algorithm
- mode: `admin_config`
```config
ipsec ike encryption gateway_id algorithm
ipsec ike encryption gateway_id aead_algorithm
no ipsec ike encryption gateway_id [algorithm]
no ipsec ike encryption gateway_id [aead_algorithm]
```

### ipsec ike queue length length
- mode: `admin_config`
```config
ipsec ike queue length length
no ipsec ike queue length [length]
```

### ipsec ike group gateway_id group [group]
- mode: `admin_config`
```config
ipsec ike group gateway_id group [group]
no ipsec ike group gateway_id [group [group]]
```

### ipsec ike hash gateway_id algorithm
- mode: `admin_config`
```config
ipsec ike hash gateway_id algorithm
no ipsec ike hash gateway_id [algorithm]
```

### ipsec log illegal-spi switch
- mode: `admin_config`
```config
ipsec log illegal-spi switch
no ipsec log illegal-spi
```

### ipsec ike payload type gateway_id type1 [type2]
- mode: `admin_config`
```config
ipsec ike payload type gateway_id type1 [type2]
no ipsec ike payload type gateway_id [type1 ...]
```

### ipsec ike backward-compatibility gateway_id type
- mode: `admin_config`
```config
ipsec ike backward-compatibility gateway_id type
```

### command_33
- mode: `admin_config`
```config
no ipsec ike backward-compatibility gateway_id [type]
```

### ipsec ike send info gateway_id info
- mode: `admin_config`
```config
ipsec ike send info gateway_id info
no ipsec ike send info gateway_id [info]
```

### ipsec ike pfs gateway_id pfs
- mode: `admin_config`
```config
ipsec ike pfs gateway_id pfs
no ipsec ike pfs gateway_id [pfs]
```

### ipsec ike xauth myname gateway_id name password
- mode: `admin_config`
```config
ipsec ike xauth myname gateway_id name password
no ipsec ike xauth myname gateway_id
```

### command_37
- mode: `admin_config`
```config
ipsec ike xauth request gateway_id auth [group_id]
no ipsec ike xauth request gateway_id [auth ...]
```

### command_38
- mode: `admin_config`
```config
ipsec ike mode-cfg address pool pool_id ip_address[/mask]
ipsec ike mode-cfg address pool pool_id ip_address-ip_address[/mask]
no ipsec ike mode-cfg address pool pool_id [ip_address ...]
```

### command_39
- mode: `admin_config`
```config
ipsec ike mode-cfg method gateway_id method [option]
no ipsec ike mode-cfg method gateway_id [method...]
```

### ipsec ike mode-cfg address gateway_id pool_id
- mode: `admin_config`
```config
ipsec ike mode-cfg address gateway_id pool_id
no ipsec ike mode-cfg address gateway_id [pool_id]
```

### ipsec ike license-key license_id key
- mode: `admin_config`
```config
ipsec ike license-key license_id key
no ipsec ike license-key license_id [...]
```

### ipsec ike license-key use gateway_id sw
- mode: `admin_config`
```config
ipsec ike license-key use gateway_id sw
no ipsec ike license-key use gateway_id [...]
```

### ipsec ike log [gateway_id] type [type]
- mode: `admin_config`
```config
ipsec ike log [gateway_id] type [type]
no ipsec ike log [gateway_id] [type]
```

### ipsec ike esp-encapsulation gateway_id encap
- mode: `admin_config`
```config
ipsec ike esp-encapsulation gateway_id encap
no ipsec ike esp-encapsulation gateway_id
```

### ipsec ike proposal-limitation gateway_id switch
- mode: `admin_config`
```config
ipsec ike proposal-limitation gateway_id switch
no ipsec ike proposal-limitation gateway_id [switch]
```

### ipsec ike message-id-control gateway_id switch
- mode: `admin_config`
```config
ipsec ike message-id-control gateway_id switch
no ipsec ike message-id-control gateway_id [switch]
```

### ipsec ike child-exchange type gateway_id type
- mode: `admin_config`
```config
ipsec ike child-exchange type gateway_id type
no ipsec ike child-exchange type gateway_id [type]
```

### ipsec ike negotiation receive gateway_id switch
- mode: `admin_config`
```config
ipsec ike negotiation receive gateway_id switch
no ipsec ike negotiation receive gateway_id [switch]
```

### command_49
- mode: `admin_config`
```config
ipsec ike duration sa gateway_id second [kbytes] [rekey rekey] [forced-reduction=del_time]
no ipsec ike duration sa gateway_id [second [kbytes] [rekey rekey] [forced-reduction=del_time]]
```

### command_50
- mode: `admin_config`
```config
ipsec sa policy policy_id gateway_id ah [ah_algorithm] [local-id=local-id] [remote-id=remote-id] [anti-replay-
```

### command_51
- mode: `admin_config`
```config
ipsec sa policy policy_id gateway_id esp [esp_algorithm] [ah_algorithm] [anti-replay-check=check]
ipsec sa policy policy_id gateway_id esp aead_algorithm [anti-replay-check=check]
no ipsec sa policy policy_id [gateway_id]
```

### ipsec refresh sa
- mode: `admin_config`
```config
ipsec refresh sa
```

### ipsec ike restrict-dangling-sa gateway_id action
- mode: `admin_config`
```config
ipsec ike restrict-dangling-sa gateway_id action
no ipsec ike restrict-dangling-sa gateway_id [action]
```

### command_54
- mode: `admin_config`
```config
ipsec ike nat-traversal gateway switch [keepalive=interval] [force=force_switch] [type=type]
no ipsec ike nat-traversal gateway [switch ...]
```

### ipsec sa delete id
- mode: `admin_config`
```config
ipsec sa delete id
```

### command_56
- mode: `admin_config`
```config
ipsec tunnel fastpath-fragment-function follow df-bit switch
no ipsec tunnel fastpath-fragment-function follow df-bit [switch]
```

### ipsec tunnel outer df-bit mode
- mode: `admin_config`
```config
ipsec tunnel outer df-bit mode
no ipsec tunnel outer df-bit [mode]
```

### ipsec tunnel policy_id
- mode: `admin_config`
```config
ipsec tunnel policy_id
no ipsec tunnel [policy_id]
```

### ipsec ipcomp type type
- mode: `admin_config`
```config
ipsec ipcomp type type
no ipsec ipcomp type [type]
```

### tunnel backup none
- mode: `admin_config`
```config
tunnel backup none
tunnel backup interface ip_address
tunnel backup pp peer_num [switch-router=switch1]
tunnel backup tunnel tunnel_num [switch-interface=switch2]
no tunnel backup
```

### tunnel template tunnel_num [tunnel_num ...]
- mode: `admin_config`
```config
tunnel template tunnel_num [tunnel_num ...]
no tunnel template
```

### tunnel select 1
- mode: `admin_config`
```config
tunnel select 1
tunnel template 8 10-20
tunnel select 2
tunnel template 100 200-300 400
```

### ipsec ike pre-shared-key 2 text himitsu2
- mode: `admin_config`
```config
ipsec ike pre-shared-key 2 text himitsu2
ipsec ike remote address 2 any
ipsec ike remote name 2 pc2
tunnel enable 2
```

### command_64
- mode: `admin_config`
```config
ipsec transport id policy_id [proto [src_port_list [dst_port_list]]]
no ipsec transport id [policy_id [proto [src_port_list [dst_port_list]]]]
```

### ipsec transport template id1 id2 [id2 ...]
- mode: `admin_config`
```config
ipsec transport template id1 id2 [id2 ...]
no ipsec transport template id1 [id2 ...]
```

### ipsec transport 1 1 udp 1701 *
- mode: `admin_config`
```config
ipsec transport 1 1 udp 1701 *
ipsec transport template 1 10 20-30
```

### pp bind interface [interface ...]
- mode: `admin_config`
```config
pp bind interface [interface ...]
no pp bind [interface]
```

### pp auth request auth [arrive-only]
- mode: `admin_config`
```config
pp auth request auth [arrive-only]
no pp auth request [auth]
```

### pp auth accept auth [auth]
- mode: `admin_config`
```config
pp auth accept auth [auth]
no pp auth accept [auth auth]
```

### show status cloud vpn [id]
- mode: `exec`
```config
show status cloud vpn [id]
```

### dns security use sw
- mode: `admin_config`
```config
dns security use sw
no dns security use [sw]
```

### dns security threat-policy set level
- mode: `admin_config`
```config
dns security threat-policy set level
dns security threat-policy set list
no dns security threat-policy set [level]
no dns security threat-policy set [list]
```

### command_73
- mode: `admin_config`
```config
dns security threat-policy custom id action threat
no dns security threat-policy custom id [action threat]
```

### dns security category-policy set level
- mode: `admin_config`
```config
dns security category-policy set level
dns security category-policy set list
no dns security category-policy set [level]
```

### no dns security category-policy set [list]
- mode: `admin_config`
```config
no dns security category-policy set [list]
```

### command_76
- mode: `admin_config`
```config
dns security category-policy custom id action category
no dns security category-policy custom id [action category]
```

### dns security exception-policy set list
- mode: `admin_config`
```config
dns security exception-policy set list
no dns security exception-policy set [list]
```

### dns security exception-policy id action address
- mode: `admin_config`
```config
dns security exception-policy id action address
no dns security exception-policy id [action address]
```

### dns security split-policy set list
- mode: `admin_config`
```config
dns security split-policy set list
no dns security split-policy set [list]
```

### dns security split-policy id domain server
- mode: `admin_config`
```config
dns security split-policy id domain server
no dns security split-policy id [domain server]
```

