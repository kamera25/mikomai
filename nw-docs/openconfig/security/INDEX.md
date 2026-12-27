---
schema: mikomai-ir-v1
doc_type: openconfig_index
id: openconfig-index-security
domain: security
category: openconfig_index
command_type: index
openconfig_paths:
- /security
yang_modules:
- security/openconfig-security-ike.yang
- security/openconfig-security-ipsec.yang
- security/openconfig-security-types.yang
- security/openconfig-security.yang
parent_index: openconfig/INDEX.md
children:
  furukawa_fitelnet:
  - vendor/furukawa_fitelnet_cmd_refe_config.md
  - vendor/furukawa_fitelnet_cmd_refe_ope.md
  nec_ix:
  - vendor/nec_ix_crm_ver10_11_1_2_dynamic_vpn.md
  - vendor/nec_ix_crm_ver10_11_1_2_ids.md
  - vendor/nec_ix_crm_ver10_11_1_2_ike.md
  - vendor/nec_ix_crm_ver10_11_1_2_ikev2_p01.md
  - vendor/nec_ix_crm_ver10_11_1_2_ikev2_p02.md
  - vendor/nec_ix_crm_ver10_11_1_2_ipsec_p01.md
  - vendor/nec_ix_crm_ver10_11_1_2_ipsec_p02.md
  - vendor/nec_ix_crm_ver10_11_1_2_l2tp.md
  - vendor/nec_ix_crm_ver10_11_1_2_mac_auth.md
  - vendor/nec_ix_crm_ver10_11_1_2_pki.md
  - vendor/nec_ix_crm_ver10_11_1_2_radius.md
  - vendor/nec_ix_crm_ver10_11_1_2_url_offload.md
  - vendor/nec_ix_crm_ver10_11_1_2_url_redirect.md
  - vendor/nec_ix_crm_ver10_11_1_2_utm_p01.md
  - vendor/nec_ix_crm_ver10_11_1_2_utm_p02.md
  - vendor/nec_ix_crm_ver10_11_1_2_utm_p03.md
  - vendor/nec_ix_crm_ver10_11_1_2_web_auth.md
  yamaha:
  - vendor/yamaha_cmdref.md
ingest_mode: repo
copyright_safe: true
keywords:
- ipsec
- ike
- ikev2
- vpn
- sa
- tunnel
- esp
- pre-shared-key
- 暗号化
- vpn
---

[Schema: mikomai-ir-v1 | DocType: openconfig_index | Brand: vendor_neutral | Domain: security | Mode: repo]
[OpenConfig: /security]
[ParentIndex: openconfig/INDEX.md]
[TreeLink: brand=furukawa_fitelnet path=vendor/furukawa_fitelnet_cmd_refe_config.md]
[TreeLink: brand=furukawa_fitelnet path=vendor/furukawa_fitelnet_cmd_refe_ope.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_dynamic_vpn.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_ids.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_ike.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_ikev2_p01.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_ikev2_p02.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_ipsec_p01.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_ipsec_p02.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_l2tp.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_mac_auth.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_pki.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_radius.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_url_offload.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_url_redirect.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_utm_p01.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_utm_p02.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_utm_p03.md]
[TreeLink: brand=nec_ix path=vendor/nec_ix_crm_ver10_11_1_2_web_auth.md]
[TreeLink: brand=yamaha path=vendor/yamaha_cmdref.md]

# OpenConfig Index: Security (IKE / IPsec) (security)

## 共通概念
- 領域概要: IPsec VPN・IKE SA・暗号化トンネル
- ルートYANGパス: `/security`
- 関連YANGモジュール数: 4

## ベンダー別IRリンク
- **furukawa_fitelnet**:
  - `vendor/furukawa_fitelnet_cmd_refe_config.md`
  - `vendor/furukawa_fitelnet_cmd_refe_ope.md`
- **nec_ix**:
  - `vendor/nec_ix_crm_ver10_11_1_2_dynamic_vpn.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_ids.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_ike.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_ikev2_p01.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_ikev2_p02.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_ipsec_p01.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_ipsec_p02.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_l2tp.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_mac_auth.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_pki.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_radius.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_url_offload.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_url_redirect.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_utm_p01.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_utm_p02.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_utm_p03.md`
  - `vendor/nec_ix_crm_ver10_11_1_2_web_auth.md`
- **yamaha**:
  - `vendor/yamaha_cmdref.md`

