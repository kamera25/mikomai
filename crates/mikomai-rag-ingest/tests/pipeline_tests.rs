use flate2::write::ZlibEncoder;
use flate2::Compression;
use mikomai_rag_ingest::extract::{extract_html, extract_pdf_bytes};
use mikomai_rag_ingest::ir::{parse_ir_markdown, render_ir_markdown};
use mikomai_rag_ingest::lint::lint_directory;
use mikomai_rag_ingest::openconfig;
use mikomai_rag_ingest::pipeline::ingest_bytes_to_dir;
use mikomai_rag_ingest::types::{IngestMode, SourceFormat, Vendor};
use mikomai_rag_ingest::validate::validate_config_with_docs;
use std::io::Write;
use std::path::PathBuf;

fn temp_root(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn build_test_pdf(content_stream: &[u8], cmap_stream: Option<&[u8]>) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(content_stream).unwrap();
    let compressed = enc.finish().unwrap();

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    pdf.extend_from_slice(b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n");
    pdf.extend_from_slice(b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n");
    pdf.extend_from_slice(b"3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R >> endobj\n");
    pdf.extend_from_slice(
        format!(
            "4 0 obj << /Length {} /Filter /FlateDecode >>\nstream\n",
            compressed.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(&compressed);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");
    if let Some(cmap) = cmap_stream {
        let mut cenc = ZlibEncoder::new(Vec::new(), Compression::default());
        cenc.write_all(cmap).unwrap();
        let ccompressed = cenc.finish().unwrap();
        pdf.extend_from_slice(
            format!(
                "5 0 obj << /Length {} /Filter /FlateDecode >>\nstream\n",
                ccompressed.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(&ccompressed);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
    }
    pdf.extend_from_slice(b"%%EOF\n");
    pdf
}

#[test]
fn openconfig_catalog_covers_all_51_domains_and_220_modules() {
    let cat = openconfig::catalog();
    assert_eq!(cat.total_domains, 51);
    assert_eq!(cat.total_modules, 220);
    assert_eq!(cat.domains.len(), 51);
    for required in [
        "interfaces",
        "vlan",
        "local-routing",
        "system",
        "bgp",
        "ospf",
        "acl",
        "nat",
        "security",
        "qos",
        "platform",
        "telemetry",
    ] {
        assert!(
            openconfig::find_domain(required).is_some(),
            "missing domain {required}"
        );
    }
}

#[test]
fn pdf_extractor_decodes_flatedecode_and_tounicode_japanese_cmap() {
    // 0001 -> '設' (U+8A2D), 0002 -> '定' (U+5B9A)
    let cmap = br#"
beginbfchar
<0001> <8A2D>
<0002> <5B9A>
endbfchar
"#;
    let stream = b"BT /F1 12 Tf 72 720 Td (VLAN 10 config) Tj T* <00010002> Tj T* (switchport mode trunk) Tj ET";
    let pdf = build_test_pdf(stream, Some(cmap));
    let (pages, text) = extract_pdf_bytes(&pdf).unwrap();
    assert_eq!(pages, 1);
    assert!(text.contains("VLAN 10 config"), "got: {text}");
    assert!(text.contains("設定"), "Japanese CMap failed, got: {text}");
    assert!(text.contains("switchport mode trunk"), "got: {text}");
}

#[test]
fn html_extractor_preserves_headings_code_and_tables() {
    let html = r#"
    <html>
      <head><style>.hidden{display:none}</style><script>alert(1)</script></head>
      <body>
        <h1>Cisco VLAN Guide</h1>
        <p>Configure access &amp; trunk ports.</p>
        <table><tr><th>Param</th><th>Range</th></tr><tr><td>vlan_id</td><td>1-4094</td></tr></table>
        <pre><code>switchport mode access
switchport access vlan 10</code></pre>
      </body>
    </html>"#;
    let md = extract_html(html);
    assert!(!md.contains("alert(1)"));
    assert!(md.contains("# Cisco VLAN Guide"));
    assert!(md.contains("access & trunk"));
    assert!(md.contains("| vlan_id | 1-4094 |"));
    assert!(md.contains("```text\nswitchport mode access\nswitchport access vlan 10\n```"));
}

#[test]
fn repo_mode_compresses_prose_while_local_mode_retains_details() {
    let sample = "\
# Cisco IP Address Reference
詳細な説明文がここにあり、著作権保護のためリポジトリ投入時には削ぎ落とされます。
`ip address` と `switchport` は併用できません。

```config
interface GigabitEthernet0/1
 ip address 192.168.10.1 255.255.255.0
 no shutdown
```
";
    let repo_dir = temp_root("mikomai-ir-repo");
    let local_dir = temp_root("mikomai-ir-local");

    let repo_summary = ingest_bytes_to_dir(
        "cisco_ip.md",
        sample.as_bytes(),
        SourceFormat::Markdown,
        &repo_dir,
        Some(Vendor::CiscoIos),
        None,
        IngestMode::Repo,
        None,
    )
    .unwrap();
    let local_summary = ingest_bytes_to_dir(
        "cisco_ip.md",
        sample.as_bytes(),
        SourceFormat::Markdown,
        &local_dir,
        Some(Vendor::CiscoIos),
        None,
        IngestMode::Local,
        None,
    )
    .unwrap();

    assert_eq!(repo_summary.vendor, "cisco_ios");
    assert_eq!(repo_summary.domain, "interfaces");
    assert!(repo_summary.constraint_count >= 1);

    let repo_md = std::fs::read_to_string(&repo_summary.written_files[0]).unwrap();
    let local_md = std::fs::read_to_string(&local_summary.written_files[0]).unwrap();

    // Repo mode strips prose and anonymizes concrete IPs.
    assert!(!repo_md.contains("詳細な説明文がここにあり"));
    assert!(!repo_md.contains("192.168.10.1"));
    assert!(repo_md.contains("{{ip_address}}"));
    assert!(repo_md.contains("copyright_safe: true"));

    // Local mode preserves full original content.
    assert!(local_md.contains("詳細な説明文がここにあり"));
    assert!(local_md.contains("192.168.10.1"));
    assert!(local_md.contains("copyright_safe: false"));

    // Index node was generated and linked, and passes lint cleanly.
    let lint = lint_directory(&repo_dir.join("openconfig"), true, &[]).unwrap();
    assert!(lint.ok, "unexpected lint issues: {:?}", lint.issues);

    let _ = std::fs::remove_dir_all(repo_dir);
    let _ = std::fs::remove_dir_all(local_dir);
}

#[test]
fn validator_enforces_conflicts_requires_non_functional_and_ranges() {
    let mut doc = parse_ir_markdown(
        r#"---
schema: mikomai-ir-v1
doc_type: vendor_ir
id: test-cisco-vlan
brand: cisco_ios
domain: vlan
openconfig_paths:
  - /network-instances/network-instance/vlans/vlan
ingest_mode: repo
copyright_safe: true
constraints:
  - id: cisco-access-trunk-conflict
    kind: conflicts_with
    severity: error
    when: "switchport mode access"
    target: "switchport mode trunk"
    reason: "Access と Trunk モードは排他"
  - id: cisco-vlan-range
    kind: param_range
    severity: error
    when: "switchport access vlan\\s+(\\d+)"
    min: 1
    max: 4094
    reason: "VLAN ID は 1..4094"
  - id: cisco-trunk-encap-req
    kind: requires
    severity: warning
    when: "switchport mode trunk"
    target: "switchport trunk encapsulation"
    reason: "一部IOS機種では事前encapsulation指定が必要"
  - id: cisco-nonfunc-l2
    kind: non_functional_when
    severity: error
    when: "ip address"
    target: "switchport"
    reason: "L2 switchport 上では ip address は機能しない"
---
# Test
"#,
        "openconfig/vlan/vendor/cisco_ios.md",
    )
    .unwrap();
    let _ = render_ir_markdown(&doc).unwrap();
    doc.relative_path = "openconfig/vlan/vendor/cisco_ios.md".into();

    let bad = "\
interface GigabitEthernet1/0/1
 switchport mode access
 switchport mode trunk
 switchport access vlan 5000
 ip address 192.0.2.1 255.255.255.0
";
    let report = validate_config_with_docs(bad, Vendor::CiscoIos, None, &[doc.clone()]);
    assert!(!report.valid);
    assert_eq!(report.errors, 3);
    assert_eq!(report.warnings, 1);

    // Different vendor should not trigger Cisco rules.
    let yamaha_report = validate_config_with_docs(bad, Vendor::Yamaha, None, &[doc]);
    assert!(yamaha_report.valid);
    assert_eq!(yamaha_report.rules_evaluated, 0);
}

#[test]
fn lint_detects_copyright_prose_and_verbatim_overlap() {
    let dir = temp_root("mikomai-ir-lint");
    let raw_src = dir.join("raw.txt");
    let copied = "これは著作権で保護された非常に長いコマンドリファレンスの説明文でありそのままリポジトリに複製してはいけないテキストです。";
    std::fs::write(&raw_src, copied).unwrap();

    let ir_dir = dir.join("ir");
    std::fs::create_dir_all(&ir_dir).unwrap();
    let bad_ir = format!(
        "---\nschema: mikomai-ir-v1\ndoc_type: vendor_ir\nid: bad\nbrand: cisco_ios\ndomain: vlan\nopenconfig_paths:\n  - /vlan\ningest_mode: repo\ncopyright_safe: true\n---\n# Bad\n{}\n",
        copied
    );
    std::fs::write(ir_dir.join("bad.md"), bad_ir).unwrap();

    let report = lint_directory(&ir_dir, true, &[&raw_src]).unwrap();
    assert!(!report.ok);
    assert!(report
        .issues
        .iter()
        .any(|i| i.code == "copyright_verbatim_overlap"));

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cjk_spacing_normalization_cleans_japanese_but_preserves_cli_commands() {
    use mikomai_rag_ingest::extract::normalize_cjk_spacing;

    let noisy = "イ ン タ フ ェース名 を指定 し ます。 ip route default gateway 192.168.1.1";
    let cleaned = normalize_cjk_spacing(noisy);
    assert!(cleaned.contains("インタフェース名"), "got: {cleaned}");
    assert!(cleaned.contains("指定します。"), "got: {cleaned}");
    assert!(
        cleaned.contains("ip route default gateway 192.168.1.1"),
        "CLI syntax damaged: {cleaned}"
    );
}

#[test]
fn multi_chapter_document_splits_by_openconfig_domain_and_filters_prose_commands() {
    use mikomai_rag_ingest::pipeline::ingest_extracted_to_dir;
    use mikomai_rag_ingest::types::{ExtractedDocument, ExtractedSection};

    let extracted = ExtractedDocument {
        format: SourceFormat::Pdf,
        source_name: "sample_cmdref.pdf".into(),
        source_sha256: "deadbeef".into(),
        title: "FITELnet F220 Command Reference".into(),
        pages: 100,
        text: "FITELnet F220 Command Reference".into(),
        sections: vec![
            ExtractedSection {
                title: "目次".into(),
                start_page: 1,
                end_page: 5,
                text: "目次 OSPF BGP NAT".into(),
            },
            ExtractedSection {
                title: "第6章 OSPFの設定".into(),
                start_page: 6,
                end_page: 40,
                text: "OSPF パケットを送信する設定を行います。\nrouter ospf 1\nospf area 0\nospf と rip は併用できません。".into(),
            },
            ExtractedSection {
                title: "第7章 BGPの設定".into(),
                start_page: 41,
                end_page: 80,
                text: "BGP 経路制御を行います。\nrouter bgp 65001\nneighbor 192.0.2.1 remote-as 65002".into(),
            },
            ExtractedSection {
                title: "第12章 NATの設定".into(),
                start_page: 81,
                end_page: 98,
                text: "ip nat inside source list 1 interface GigaEthernet0/0 overload".into(),
            },
            ExtractedSection {
                title: "索引".into(),
                start_page: 99,
                end_page: 100,
                text: "索引".into(),
            },
        ],
    };

    let out_dir = temp_root("mikomai-ir-multi");
    let summary = ingest_extracted_to_dir(
        &extracted,
        &out_dir,
        Some(Vendor::FurukawaFitelnet),
        None,
        IngestMode::Repo,
        None,
    )
    .unwrap();

    assert!(
        summary.domains.contains(&"ospf".to_owned()),
        "domains: {:?}",
        summary.domains
    );
    assert!(
        summary.domains.contains(&"bgp".to_owned()),
        "domains: {:?}",
        summary.domains
    );
    assert!(
        summary.domains.contains(&"nat".to_owned()),
        "domains: {:?}",
        summary.domains
    );
    assert!(
        summary.constraint_count >= 1,
        "expected constraint without backticks"
    );

    let ospf_md = std::fs::read_to_string(
        out_dir.join("openconfig/ospf/vendor/furukawa_fitelnet_sample_cmdref.md"),
    )
    .unwrap();
    assert!(ospf_md.contains("router ospf 1"), "ospf_md:\n{ospf_md}");
    assert!(
        !ospf_md.contains("OSPF パケットを送信する設定を行います"),
        "Japanese prose leaked into command template:\n{ospf_md}"
    );

    let lint = lint_directory(&out_dir.join("openconfig"), true, &[]).unwrap();
    assert!(lint.ok, "lint failed: {:?}", lint.issues);

    let _ = std::fs::remove_dir_all(out_dir);
}

#[test]
fn extracts_formatted_manual_syntax_blocks_for_fitelnet_and_yamaha() {
    use mikomai_rag_ingest::pipeline::ingest_extracted_to_dir;
    use mikomai_rag_ingest::types::ExtractedDocument;

    let fitelnet_text = "\
25.2.1 class-map
【機能】
class-map設定モードへの移行
【入力形式】
class-map <class-map名>
no class-map <class-map名>
【動作モード】
基本設定モード

25.2.7 match ip dscp
【入力形式】
match ip dscp {<DSCP値>|<DSCP名>}
no match ip dscp {<DSCP値>|<DSCP名>}

25.3.1 policy-map
【入力形式】
policy-map <policy-map名>
no policy-map <policy-map名>

3.12.1 service-policy
【入力形式】
service-policy {input | output} <policy-map名>
no service-policy {input | output} [<policy-map名>]
";

    let yamaha_text = "\
[書式]
queue class filter num class1[/class2] [cos=cos] ip src_addr [dest_addr]
[説明]
クラス分けフィルタを定義します。
";

    let out_dir = temp_root("mikomai-ir-manual-syntax");
    let fitelnet_doc = ExtractedDocument {
        format: SourceFormat::Pdf,
        source_name: "fitelnet_qos_sample.pdf".into(),
        source_sha256: "1111".into(),
        title: "FITELnet QoS".into(),
        pages: 2,
        text: fitelnet_text.into(),
        sections: Vec::new(),
    };
    let yamaha_doc = ExtractedDocument {
        format: SourceFormat::Pdf,
        source_name: "yamaha_qos_sample.pdf".into(),
        source_sha256: "2222".into(),
        title: "Yamaha QoS".into(),
        pages: 1,
        text: yamaha_text.into(),
        sections: Vec::new(),
    };

    let f_sum = ingest_extracted_to_dir(
        &fitelnet_doc,
        &out_dir,
        Some(Vendor::FurukawaFitelnet),
        Some("qos"),
        IngestMode::Repo,
        None,
    )
    .unwrap();
    let y_sum = ingest_extracted_to_dir(
        &yamaha_doc,
        &out_dir,
        Some(Vendor::Yamaha),
        Some("qos"),
        IngestMode::Repo,
        None,
    )
    .unwrap();

    let f_md = std::fs::read_to_string(&f_sum.written_files[0]).unwrap();
    for expected in [
        "class-map <class-map名>",
        "match ip dscp {<DSCP値>|<DSCP名>}",
        "policy-map <policy-map名>",
        "service-policy {input | output} <policy-map名>",
    ] {
        assert!(f_md.contains(expected), "missing `{expected}` in:\n{f_md}");
    }
    assert!(
        !f_md.contains("class-map設定モードへの移行"),
        "prose leaked:\n{f_md}"
    );

    let y_md = std::fs::read_to_string(&y_sum.written_files[0]).unwrap();
    assert!(
        y_md.contains("queue class filter num class1[/class2] [cos=cos] ip src_addr [dest_addr]"),
        "missing Yamaha syntax in:\n{y_md}"
    );
    assert!(
        !y_md.contains("クラス分けフィルタを定義します"),
        "prose leaked:\n{y_md}"
    );

    let _ = std::fs::remove_dir_all(out_dir);
}

#[test]
fn extracts_nec_ix_bare_syntax_marker_and_strips_prose() {
    use mikomai_rag_ingest::pipeline::ingest_extracted_to_dir;
    use mikomai_rag_ingest::types::ExtractedDocument;

    let nec_ix_text = "\
IX2000/IX3000 シリーズ コマンドリファレンスマニュアル 10.11
■ 回線速度設定
入力形式
speed SPEED
no speed
パラメータ
SPEED: 10/100/1000/auto
説明
回線速度を固定速度あるいはオートネゴシエーションに設定します。
デフォルト値
auto
■ VLAN グループ設定
入力形式
vlan-group GROUP port PORT [PORT [ ... ]]
no vlan-group GROUP [port PORT [ PORT [ ... ]]]
パラメータ
GROUP: グループ番号
";

    assert_eq!(Vendor::parse("nec_ix"), Some(Vendor::NecIx));
    assert_eq!(Vendor::parse("IX2215"), Some(Vendor::NecIx));
    assert_eq!(Vendor::infer_from_text(nec_ix_text), Vendor::NecIx);

    let out_dir = temp_root("mikomai-ir-nec-ix");
    let doc = ExtractedDocument {
        format: SourceFormat::Pdf,
        source_name: "CRM-ver10.11-1.2.pdf".into(),
        source_sha256: "3333".into(),
        title: "IX2000/IX3000シリーズ コマンドリファレンスマニュアル 10.11".into(),
        pages: 2,
        text: nec_ix_text.into(),
        sections: Vec::new(),
    };

    let summary = ingest_extracted_to_dir(
        &doc,
        &out_dir,
        None,
        Some("interfaces"),
        IngestMode::Repo,
        None,
    )
    .unwrap();

    assert_eq!(summary.vendor, "nec_ix");
    let md = std::fs::read_to_string(&summary.written_files[0]).unwrap();
    assert!(md.contains("brand: nec_ix"), "md:\n{md}");
    assert!(md.contains("os_version: Ver.10.11"), "md:\n{md}");
    assert!(md.contains("copyright_safe: true"), "md:\n{md}");
    assert!(md.contains("speed SPEED"), "md:\n{md}");
    assert!(md.contains("vlan-group GROUP port PORT"), "md:\n{md}");
    assert!(!md.contains("回線速度を固定速度"), "prose leaked:\n{md}");

    let lint = lint_directory(&out_dir.join("openconfig"), true, &[]).unwrap();
    assert!(lint.ok, "lint failed: {:?}", lint.issues);

    let _ = std::fs::remove_dir_all(out_dir);
}
