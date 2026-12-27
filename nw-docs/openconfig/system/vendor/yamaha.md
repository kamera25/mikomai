---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-yamaha
brand: yamaha
os_version: Rev.15
target_model: RTX1210 RTX1300
domain: system
category: configuration
command_type: ir_reference
openconfig_paths:
- /system/config/hostname
- /system/config
yang_modules:
- system/openconfig-aaa-radius.yang
- system/openconfig-aaa-tacacs.yang
- system/openconfig-aaa-types.yang
- system/openconfig-aaa.yang
- system/openconfig-alarm-types.yang
parent_index: openconfig/system/INDEX.md
ingest_mode: repo
copyright_safe: true
keywords:
- system
- hostname
- domain-name
- dns
- ntp
- clock
- timezone
- syslog
- logging
- aaa
- radius
- tacacs
- snmp
- ssh
- telnet
- grpc
- gnmi
- alarm
- license
- copy running-config startup-config
- save
- write memory
- show running-config
- show config
- show logging
- ホスト名
- 時刻
- ログ
- 保存
- 設定保存
- 認証
- 管理
- コンフィグ
- yamaha
parameters:
- name: hostname
  type: string
  required: true
constraints: []
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: yamaha | Domain: system | Mode: repo]
[OpenConfig: /system/config/hostname, /system/config]
[ParentIndex: openconfig/system/INDEX.md]

# yamaha — System Configuration & Operations IR

## 共通概念
- Yamaha RTXでは prompt 設定・show config・save で管理

## パラメータ制約
- `hostname`: type=string, required

## コマンドテンプレート
### プロンプト/ホスト名設定
- mode: `admin_config`
```config
console prompt {{hostname}}
```

### 設定確認・保存
- mode: `exec`
```config
show config
save
```
