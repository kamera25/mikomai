---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: system-furukawa_fitelnet
brand: furukawa_fitelnet
os_version: FX-Series
target_model: F220 FX201 FX310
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
- furukawa_fitelnet
parameters:
- name: hostname
  type: string
  required: true
  pattern: ^[A-Za-z0-9][A-Za-z0-9-]{0,62}$
constraints:
- id: fitelnet-hostname-pattern
  kind: param_pattern
  severity: error
  when: ^hostname\s+(\S+)
  target: ^[A-Za-z0-9][A-Za-z0-9-]{0,62}$
  reason: hostname は英数字・ハイフン（63文字以内）で指定すること
---

[Schema: mikomai-ir-v1 | DocType: vendor_ir | Brand: furukawa_fitelnet | Domain: system | Mode: repo]
[OpenConfig: /system/config/hostname, /system/config]
[ParentIndex: openconfig/system/INDEX.md]

# furukawa_fitelnet — System Configuration & Operations IR

## 共通概念
- Fitelnetでのホスト名設定および設定確認

## パラメータ制約
- `hostname`: type=string, required, pattern=`^[A-Za-z0-9][A-Za-z0-9-]{0,62}$`

## 制約ルール (IR Validation)
- [error] `fitelnet-hostname-pattern` (param_pattern): when `^hostname\s+(\S+)` -> `^[A-Za-z0-9][A-Za-z0-9-]{0,62}$` — hostname は英数字・ハイフン（63文字以内）で指定すること

## コマンドテンプレート
### ホスト名設定
- mode: `config`
```config
hostname {{hostname}}
```

### 設定保存
- mode: `exec`
```config
save
```
