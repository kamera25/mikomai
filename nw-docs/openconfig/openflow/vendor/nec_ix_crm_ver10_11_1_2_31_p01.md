---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: openflow-nec_ix-crm_ver10_11_1_2-31_p01
brand: nec_ix
os_version: Ver.10.11
target_model: IX2000 IX3000 IX2107 IX2215 IX2235 IX2310 IX3315
domain: openflow
category: reference
command_type: configure
openconfig_paths:
- /openflow
yang_modules:
- openflow/openconfig-openflow-types.yang
- openflow/openconfig-openflow.yang
parent_index: openconfig/openflow/INDEX.md
ingest_mode: repo
copyright_safe: true
source_sha256: c1f464f96b6fb2eec84112853b60080e7f028788b159a7f45077a1625631a4b4
keywords:
- openflow
- nec_ix
- sdn
- nec
- univerge
- openflow編
- crm
- ver10
- action-buckets
- flow-cache
- flow-entry
- hash
parameters:
- name: vlan_id
  type: int
  required: false
  min: 1
  max: 4094
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: nec_ix | Domain: openflow | Mode: repo]
[OpenConfig: /openflow]
[ParentIndex: openconfig/openflow/INDEX.md]

# NEC UNIVERGE IX OpenFlow / 31. OpenFlow編 [1/2] (crm ver10 11 1 2)

## 共通概念
- OpenConfig領域: OpenFlow (/openflow)
- 抽出コマンドテンプレート数: 25, 制約ルール数: 0
- 章: 31. OpenFlow編 [1/2]

## パラメータ制約
- `vlan_id`: type=int, range=1..4094

## コマンドテンプレート
### action-buckets [watch-port OF-PORT] action
- mode: `config`
```config
action-buckets [watch-port OF-PORT] action
```

### flow-cache {hard-timeout HARD-TIMEOUT | idle-
- mode: `config`
```config
flow-cache {hard-timeout HARD-TIMEOUT | idle-
timeout IDLE-TIMEOUT} [max-entry MAX-
ENTRY]
no flow-cache
OpenFlow
```

### flow-entry priority PRI match MATCH instruction
- mode: `config`
```config
flow-entry priority PRI match MATCH instruction
INSTRUCTION
no flow-entry priority PRI match MATCH
instruction INSTRUCTION
```

### hash key KEY [PREFIX-LEN|ETHMASK] [KEY
- mode: `config`
```config
hash key KEY [PREFIX-LEN|ETHMASK] [KEY
```

### openflow channel queue-limit LLDP-LIMIT
- mode: `config`
```config
openflow channel queue-limit LLDP-LIMIT
CONTROL-LIMIT HIGH-LIMIT MEDIUM-LIMIT
LOW-LIMIT
no openflow channel queue-limit
```

### openflow channel rate-limit packet-in type
- mode: `config`
```config
openflow channel rate-limit packet-in type
{ unicast | all } count COUNT timeout
TIMEOUT
no openflow channel rate-limit packet-in
```

### openflow controller priority PRI ipv4 ADDRESS
- mode: `config`
```config
openflow controller priority PRI ipv4 ADDRESS
```

### openflow dpid DPID
- mode: `config`
```config
openflow dpid DPID
no openflow dpid
31-5
```

### openflow enable
- mode: `config`
```config
openflow enable
no openflow enable
```

### openflow flow-table TABLE-ID
- mode: `config`
```config
openflow flow-table TABLE-ID
no openflow flow-table TABLE-ID
```

### openflow group GROUP-ID TYPE
- mode: `config`
```config
openflow group GROUP-ID TYPE
no openflow group GROUP-ID
```

### openflow instructions NAME { goto-table TABLE-
- mode: `config`
```config
openflow instructions NAME { goto-table TABLE-
ID | write-actions [out-port OF-PORT]
```

### openflow ip tcp adjust-mss MSS
- mode: `config`
```config
openflow ip tcp adjust-mss MSS
no openflow ip tcp adjust-mss
```

### openflow ipv6 tcp adjust-mss MSS
- mode: `config`
```config
openflow ipv6 tcp adjust-mss MSS
no openflow ipv6 tcp adjust-mss
```

### openflow match NAME [TYPE1 VALUE1
- mode: `config`
```config
openflow match NAME [TYPE1 VALUE1
```

### openflow port number PORT-NUMBER name
- mode: `config`
```config
openflow port number PORT-NUMBER name
PORT-NAME [access vlan VLAN-ID]
no openflow port
```

### openflow table max-id MAX-ID
- mode: `config`
```config
openflow table max-id MAX-ID
no openflow table max-id
```

### tablemiss-entry {instruction INSTRUCTION |
- mode: `config`
```config
tablemiss-entry {instruction INSTRUCTION |
goto-table TABLE }
no tablemiss-entry
```

### table-name NAME
- mode: `config`
```config
table-name NAME
no table-name
```

### show openflow controller
- mode: `exec`
```config
show openflow controller
```

### show openflow flow-cache [table-id TABLE-ID]
- mode: `exec`
```config
show openflow flow-cache [table-id TABLE-ID]
```

### show openflow flow-entry [serial SERIAL |
- mode: `exec`
```config
show openflow flow-entry [serial SERIAL |
summary | table-id TABLE-ID [ summary |
priority PRIORITY | match-field {in-port OF-
PORT | ethtype ETHTYPE | {ipv4|ipv6}
{src|dest} IPADDR}]]
```

### show openflow group-entry [GROUP-ID]
- mode: `exec`
```config
show openflow group-entry [GROUP-ID]
```

### show openflow port [PORT | summary]
- mode: `exec`
```config
show openflow port [PORT | summary]
```

### show openflow switch
- mode: `exec`
```config
show openflow switch
```

