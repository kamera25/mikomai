//! OpenConfig specification catalog (all 51 domains / 220 YANG modules from
//! `openconfig/public/release/models`) and tree classification/traversal helpers.

use crate::types::{IrDocType, IrDocument, Vendor};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenConfigModuleEntry {
    pub name: String,
    pub yang_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenConfigDomainEntry {
    pub id: String,
    pub title: String,
    pub summary_ja: String,
    pub root_path: String,
    pub keywords: Vec<String>,
    pub modules: Vec<OpenConfigModuleEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenConfigCatalog {
    pub source: String,
    pub total_domains: usize,
    pub total_modules: usize,
    pub domains: Vec<OpenConfigDomainEntry>,
}

pub static OPENCONFIG_CATALOG: LazyLock<OpenConfigCatalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("openconfig_modules.json"))
        .expect("embedded OpenConfig catalog must be valid JSON")
});

pub fn catalog() -> &'static OpenConfigCatalog {
    &OPENCONFIG_CATALOG
}

pub fn find_domain(id: &str) -> Option<&'static OpenConfigDomainEntry> {
    let target = id.trim().to_ascii_lowercase();
    OPENCONFIG_CATALOG
        .domains
        .iter()
        .find(|d| d.id.eq_ignore_ascii_case(&target))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainClassification {
    pub domain: String,
    pub openconfig_paths: Vec<String>,
    pub yang_modules: Vec<String>,
    pub score: usize,
}

/// Deterministically classify extracted document text into the best matching
/// OpenConfig domain(s), root YANG path(s), and module list.
pub fn classify_text(text: &str, title: &str) -> DomainClassification {
    let lower_title = title.to_ascii_lowercase();
    let lower_body = text.to_ascii_lowercase();

    // Direct title-level hints for Japanese and English command-reference chapters.
    if let Some(hint_id) = title_domain_hint(&lower_title) {
        if let Some(domain) = find_domain(hint_id) {
            let mut paths = vec![domain.root_path.clone()];
            if let Some(subpath) = refine_openconfig_path(&domain.id, &lower_title, &lower_body) {
                if !paths.contains(&subpath) {
                    paths.insert(0, subpath);
                }
            }
            let modules = domain
                .modules
                .iter()
                .take(5)
                .map(|m| m.yang_file.clone())
                .collect();
            return DomainClassification {
                domain: domain.id.clone(),
                openconfig_paths: paths,
                yang_modules: modules,
                score: 100,
            };
        }
    }

    let mut scored: Vec<(&OpenConfigDomainEntry, usize)> = OPENCONFIG_CATALOG
        .domains
        .iter()
        .filter(|d| !matches!(d.id.as_str(), "_root" | "types" | "extensions" | "catalog"))
        .map(|domain| {
            let mut score = 0usize;
            for kw in &domain.keywords {
                let k = kw.to_ascii_lowercase();
                if lower_title.contains(&k) {
                    score += 8;
                }
                let occurrences = lower_body.matches(&k).count().min(4);
                score += occurrences * if k.len() >= 5 { 2 } else { 1 };
            }
            if lower_title.contains(&domain.id.to_ascii_lowercase()) {
                score += 10;
            }
            (domain, score)
        })
        .collect();

    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));

    let best = scored
        .first()
        .filter(|(_, s)| *s > 0)
        .map(|(d, s)| (*d, *s))
        .unwrap_or_else(|| {
            let fallback = find_domain("system").unwrap_or(&OPENCONFIG_CATALOG.domains[0]);
            (fallback, 0)
        });

    let mut paths = vec![best.0.root_path.clone()];
    for (domain, score) in scored.iter().skip(1).take(2) {
        if *score >= best.1.saturating_mul(2) / 3
            && *score >= 4
            && !paths.contains(&domain.root_path)
        {
            paths.push(domain.root_path.clone());
        }
    }

    // Refine path to specific OpenConfig subtrees when obvious commands appear.
    let refined = refine_openconfig_path(&best.0.id, &lower_title, &lower_body);
    if let Some(subpath) = refined {
        if !paths.contains(&subpath) {
            paths.insert(0, subpath);
        }
    }

    let modules = best
        .0
        .modules
        .iter()
        .take(5)
        .map(|m| m.yang_file.clone())
        .collect();

    DomainClassification {
        domain: best.0.id.clone(),
        openconfig_paths: paths,
        yang_modules: modules,
        score: best.1,
    }
}

fn title_domain_hint(lower_title: &str) -> Option<&'static str> {
    let rules: &[(&[&str], &str)] = &[
        (&["ospf", "ospfv3"], "ospf"),
        (&["bgp"], "bgp"),
        (&["bfd"], "bfd"),
        (&["vlan", "switchport"], "vlan"),
        (&["nat", "napt", "masquerade", "map-e"], "nat"),
        (
            &["アクセスリスト", "access-list", "フィルタ", "filter", "acl"],
            "acl",
        ),
        (&["route-map", "routing-policy", "経路制御"], "policy"),
        (
            &["ポリシールーティング", "policy-based", "pbr"],
            "policy-forwarding",
        ),
        (&["vrf", "bridge", "ブリッジ"], "network-instance"),
        (
            &[
                "ipsec",
                "ike",
                "pki",
                "ids",
                "utm",
                "l2tp",
                "pptp",
                "vpn",
                "デジタル証明書",
                "radius",
                "セキュリティー",
                "セキュリティ",
                "端末認証",
                "mac認証",
                "web認証",
                "リモートアクセス",
                "urlリダイレクト",
                "urlオフロード",
            ],
            "security",
        ),
        (&["dhcp"], "relay-agent"),
        (
            &[
                "qos",
                "cos",
                "優先制御",
                "帯域制御",
                "ポリシーマップ",
                "クラスマップ",
            ],
            "qos",
        ),
        (
            &["マルチキャスト", "multicast", "igmp", "pim", "mld"],
            "multicast",
        ),
        (
            &[
                "sflow",
                "netflow",
                "サンプリング",
                "パケットキャプチャ",
                "アプリケーション解析",
            ],
            "sampling",
        ),
        (
            &[
                "sla",
                "回線品質",
                "twamp",
                "通信確認",
                "診断",
                "icmp",
                "ping",
                "traceroute",
                "nslookup",
                "生存通知",
                "ネットワークモニタ",
            ],
            "probes",
        ),
        (&["lldp", "cdp"], "lldp"),
        (&["lacp", "link aggregation", "etherchannel"], "lacp"),
        (&["spanning-tree", "stp", "rstp", "ループ検出"], "stp"),
        (&["openflow"], "openflow"),
        (
            &["static", "rip", "ルーティング", "routing"],
            "local-routing",
        ),
        (
            &[
                "インタフェース",
                "インターフェース",
                "interface",
                "ethernet",
                "arp",
                "crtp",
                "pppoe",
                "ppp",
                "トンネリング",
                "トンネル",
                "tunnel",
                "etherip",
                "ipinip",
                "ipip",
                "vrrp",
                "冗長構成",
                "フレキシブル",
                "lan/wan",
                "ipv4",
                "ipv6",
                "ip の設定",
                "isdn",
                "ngn",
                "pri ",
                "lte",
                "モデム",
                "モバイル",
            ],
            "interfaces",
        ),
        (
            &[
                "アラーム",
                "ハードウェア",
                "usb",
                "外部メモリ",
                "状態の表示",
                "platform",
                "統計",
                "保守",
            ],
            "platform",
        ),
        (
            &[
                "snmp",
                "syslog",
                "ロギング",
                "logging",
                "error-log",
                "テクニカルサポート",
                "telnet",
                "ssh",
                "ブートモニタ",
                "ブートコンフィグ",
                "ソフトウェア",
                "リンクマネージャ",
                "アドレス通知",
                "wake on lan",
                "コンフィグレーションチェック",
                "dns",
                "ntp",
                "sntp",
                "装置",
                "機器の設定",
                "cliの操作",
                "オペレーションモード",
                "グローバルコンフィグ",
                "操作",
                "設定の表示",
                "スケジュール",
                "スケジューラ",
                "コマンドリスト",
                "アクションリスト",
                "ネットワーク管理",
                "tcp/udp",
                "http",
                "webサーバ",
                "rest api",
                "コンテナ",
                "イベントアクション",
            ],
            "system",
        ),
    ];
    for (patterns, domain) in rules {
        if patterns.iter().any(|p| lower_title.contains(p)) {
            return Some(domain);
        }
    }
    None
}

fn refine_openconfig_path(domain: &str, title: &str, body: &str) -> Option<String> {
    let combined = format!("{title}\n{body}");
    match domain {
        "interfaces" => {
            if combined.contains("ip address") || combined.contains("ipv4") || combined.contains("ip lan") {
                Some("/interfaces/interface/subinterfaces/subinterface/ipv4/addresses/address".into())
            } else if combined.contains("ipv6") {
                Some("/interfaces/interface/subinterfaces/subinterface/ipv6/addresses/address".into())
            } else if combined.contains("tunnel") || combined.contains("gre") {
                Some("/interfaces/interface/tunnel".into())
            } else if combined.contains("mtu") || combined.contains("speed") || combined.contains("duplex") {
                Some("/interfaces/interface/ethernet/config".into())
            } else {
                Some("/interfaces/interface/config".into())
            }
        }
        "vlan" => {
            if combined.contains("trunk") || combined.contains("channel-group") {
                Some("/interfaces/interface/ethernet/switched-vlan/config/trunk-vlans".into())
            } else if combined.contains("access") || combined.contains("access-vlan") {
                Some("/interfaces/interface/ethernet/switched-vlan/config/access-vlan".into())
            } else {
                Some("/network-instances/network-instance/vlans/vlan".into())
            }
        }
        "local-routing" => Some("/network-instances/network-instance/protocols/protocol[identifier=STATIC]/static-routes/static".into()),
        "system" => {
            if combined.contains("hostname") || combined.contains("ホスト名") {
                Some("/system/config/hostname".into())
            } else if combined.contains("ntp") || combined.contains("時刻") || combined.contains("clock") {
                Some("/system/ntp/servers/server".into())
            } else if combined.contains("dns") || combined.contains("name-server") {
                Some("/system/dns/servers/server".into())
            } else if combined.contains("syslog") || combined.contains("logging") || combined.contains("ログ") {
                Some("/system/logging/remote-servers/remote-server".into())
            } else if combined.contains("snmp") {
                Some("/system/snmp".into())
            } else if combined.contains("aaa") || combined.contains("radius") || combined.contains("tacacs") {
                Some("/system/aaa".into())
            } else if combined.contains("ssh") {
                Some("/system/ssh-server".into())
            } else {
                Some("/system/config".into())
            }
        }
        "ospf" => Some("/network-instances/network-instance/protocols/protocol[identifier=OSPF]/ospfv2/areas/area".into()),
        "bgp" => Some("/network-instances/network-instance/protocols/protocol[identifier=BGP]/bgp/neighbors/neighbor".into()),
        "acl" => Some("/acl/acl-sets/acl-set/acl-entries/acl-entry".into()),
        "nat" => Some("/nat/instances/instance".into()),
        "lldp" => Some("/lldp/interfaces/interface".into()),
        "lacp" => Some("/lacp/interfaces/interface".into()),
        "stp" => Some("/stp/global".into()),
        "relay-agent" => Some("/relay-agent/dhcp/interfaces/interface".into()),
        "qos" => Some("/qos/interfaces/interface".into()),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeSummaryNode {
    pub domain: String,
    pub title: String,
    pub root_path: String,
    pub yang_modules: usize,
    pub index_path: Option<String>,
    pub vendor_docs: BTreeMap<String, Vec<String>>,
}

/// Inspect an OpenConfig IR directory (such as `nw-docs/openconfig`) and return
/// a navigable tree summary across domains and vendors.
pub fn inspect_tree(
    root: Option<&Path>,
    domain_filter: Option<&str>,
    vendor_filter: Option<Vendor>,
    query: Option<&str>,
) -> Vec<TreeSummaryNode> {
    let docs = root
        .filter(|p| p.is_dir())
        .map(crate::ir::load_ir_documents_from_dir)
        .unwrap_or_default();

    let mut index_by_domain: BTreeMap<String, IrDocument> = BTreeMap::new();
    let mut vendor_by_domain: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for doc in docs {
        let dom = doc.frontmatter.domain.clone();
        match doc.frontmatter.doc_type {
            IrDocType::OpenconfigIndex if !dom.is_empty() => {
                index_by_domain.insert(dom, doc);
            }
            IrDocType::VendorIr if !dom.is_empty() => {
                let brand = if doc.frontmatter.brand.is_empty() {
                    "generic".to_owned()
                } else {
                    doc.frontmatter.brand.clone()
                };
                vendor_by_domain
                    .entry(dom)
                    .or_default()
                    .entry(brand)
                    .or_default()
                    .push(doc.relative_path.clone());
            }
            _ => {}
        }
    }

    let query_lower = query
        .map(|q| q.trim().to_ascii_lowercase())
        .filter(|q| !q.is_empty());

    OPENCONFIG_CATALOG
        .domains
        .iter()
        .filter(|d| {
            domain_filter
                .map(|f| d.id.eq_ignore_ascii_case(f.trim()))
                .unwrap_or(true)
        })
        .filter(|d| {
            let Some(q) = &query_lower else { return true };
            d.id.to_ascii_lowercase().contains(q)
                || d.title.to_ascii_lowercase().contains(q)
                || d.summary_ja.to_ascii_lowercase().contains(q)
                || d.root_path.to_ascii_lowercase().contains(q)
                || d.keywords
                    .iter()
                    .any(|k| k.to_ascii_lowercase().contains(q))
                || d.modules
                    .iter()
                    .any(|m| m.name.to_ascii_lowercase().contains(q))
        })
        .map(|d| {
            let mut vendors = vendor_by_domain.remove(&d.id).unwrap_or_default();
            if let Some(idx) = index_by_domain.get(&d.id) {
                let idx_parent = Path::new(&idx.relative_path).parent();
                for (brand, paths) in &idx.frontmatter.children {
                    let entry = vendors.entry(brand.clone()).or_default();
                    for p in paths {
                        let normalized = match idx_parent {
                            Some(parent) if !parent.as_os_str().is_empty() => {
                                parent.join(p).to_string_lossy().replace('\\', "/")
                            }
                            _ => p.clone(),
                        };
                        if !entry.contains(&normalized) {
                            entry.push(normalized);
                        }
                    }
                }
            }
            if let Some(vf) = vendor_filter {
                let key = vf.as_brand();
                vendors.retain(|k, _| k == key);
            }
            for list in vendors.values_mut() {
                list.sort();
            }
            TreeSummaryNode {
                domain: d.id.clone(),
                title: d.title.clone(),
                root_path: d.root_path.clone(),
                yang_modules: d.modules.len(),
                index_path: index_by_domain.get(&d.id).map(|i| i.relative_path.clone()),
                vendor_docs: vendors,
            }
        })
        .collect()
}

pub fn format_tree_text(nodes: &[TreeSummaryNode]) -> String {
    let mut out = format!(
        "OpenConfig Tree ({} domains shown / {} total catalog modules)\n",
        nodes.len(),
        OPENCONFIG_CATALOG.total_modules
    );
    for node in nodes {
        out.push_str(&format!(
            "- {} ({}) [{} YANG modules]\n",
            node.domain, node.root_path, node.yang_modules
        ));
        if let Some(idx) = &node.index_path {
            out.push_str(&format!("  index: {idx}\n"));
        }
        for (brand, paths) in &node.vendor_docs {
            out.push_str(&format!("  {brand}: {}\n", paths.join(", ")));
        }
    }
    out
}

/// Resolve relative tree links from an `INDEX.md` document path.
pub fn resolve_child_path(index_file: &Path, relative_link: &str) -> PathBuf {
    let parent = index_file.parent().unwrap_or_else(|| Path::new("."));
    let cleaned = relative_link.trim().trim_start_matches("./");
    parent.join(cleaned)
}
