//! Markdown knowledge-store adapter backed by SQLite (`knowledge_docs`).
use crate::error::{AdapterError, AdapterResult};
use mikomai_core::port::{PlanDecision, PlannerPort, PortFuture, SearchHit, SearchPort};
use mikomai_core::TaskSnapshot;
use mikomai_store::SqliteStore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const KNOWLEDGE_SCHEMA_SQL: &str = "CREATE TABLE IF NOT EXISTS knowledge_docs (
        source TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        content TEXT NOT NULL
    );";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeDocument {
    pub source: String,
    pub title: String,
    pub content: String,
}
pub struct KnowledgeStore {
    root: PathBuf,
}
impl KnowledgeStore {
    pub fn at(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }
    fn open_store(&self) -> AdapterResult<SqliteStore> {
        let store = SqliteStore::open(&self.root).map_err(AdapterError::storage)?;
        store
            .with_conn(|conn| {
                conn.execute_batch(KNOWLEDGE_SCHEMA_SQL)
                    .map_err(|e| format!("Failed to initialize knowledge_docs table: {e}"))
            })
            .map_err(AdapterError::storage)?;
        Ok(store)
    }
    pub fn ingest(&self, input: impl AsRef<Path>) -> AdapterResult<usize> {
        let mut files = Vec::new();
        collect_markdown(input.as_ref(), &mut files)?;
        let store = self.open_store()?;
        let mut docs = Vec::with_capacity(files.len());
        for file in &files {
            let raw = fs::read_to_string(file)
                .map_err(|e| AdapterError::storage(format!("{}: {e}", file.display())))?;
            docs.push((file.to_string_lossy().into_owned(), title(&raw, file), raw));
        }
        store
            .with_transaction(|conn| {
                let mut stmt = conn
                    .prepare(
                        "INSERT INTO knowledge_docs (source, title, content)
                         VALUES (?1, ?2, ?3)
                         ON CONFLICT(source) DO UPDATE SET
                             title = excluded.title,
                             content = excluded.content",
                    )
                    .map_err(|e| e.to_string())?;
                for (source, doc_title, content) in &docs {
                    stmt.execute(mikomai_store::params![source, doc_title, content])
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            })
            .map_err(AdapterError::storage)?;
        Ok(files.len())
    }
    fn search_sync(&self, query: &str, limit: usize) -> AdapterResult<Vec<SearchHit>> {
        if limit == 0 || !self.root.exists() {
            return Ok(Vec::new());
        }
        let (vendor_filter, cleaned_query) = extract_vendor_context(query);
        let terms = query_terms(&cleaned_query);
        if terms.is_empty() {
            return Ok(Vec::new());
        }

        let store = self.open_store()?;
        let raw_docs: Vec<KnowledgeDocument> = store
            .with_conn(|conn| {
                let mut stmt = conn
                    .prepare("SELECT source, title, content FROM knowledge_docs")
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map([], |row| {
                        Ok(KnowledgeDocument {
                            source: row.get(0)?,
                            title: row.get(1)?,
                            content: row.get(2)?,
                        })
                    })
                    .map_err(|e| e.to_string())?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())
            })
            .map_err(AdapterError::storage)?;

        let mut docs: Vec<(KnowledgeDocument, String, String, Option<String>, bool)> = Vec::new();
        for doc in raw_docs {
            let (doc_brand, is_index) = infer_doc_brand(&doc);
            if let Some(ref target_brand) = vendor_filter {
                if let Some(ref actual_brand) = doc_brand {
                    if actual_brand != target_brand && actual_brand != "generic" && !is_index {
                        continue;
                    }
                }
            }
            let title_and_path = format!("{}\n{}", doc.title, doc.source).to_lowercase();
            let body_lower = doc.content.to_lowercase();
            docs.push((doc, title_and_path, body_lower, doc_brand, is_index));
        }

        if docs.is_empty() {
            return Ok(Vec::new());
        }

        let total_docs = docs.len() as f32;
        let term_weights: Vec<(String, f32)> = terms
            .iter()
            .map(|term| {
                let df = docs
                    .iter()
                    .filter(|(_, tp, body, _, _)| {
                        tp.contains(term.as_str()) || body.contains(term.as_str())
                    })
                    .count() as f32;
                let idf = ((total_docs + 1.0) / (df + 1.0)).ln() + 1.0;
                let stop_factor = if is_generic_query_word(term) {
                    0.25
                } else {
                    1.0
                };
                (term.clone(), idf * stop_factor)
            })
            .collect();

        let max_possible: f32 = term_weights.iter().map(|(_, w)| *w).sum();
        if max_possible <= 0.0 {
            return Ok(Vec::new());
        }

        let mut hits: Vec<(f32, SearchHit)> = Vec::new();
        for (doc, title_and_path, body_lower, doc_brand, is_index) in docs {
            let mut matched_weight = 0.0f32;
            let mut title_bonus = 0.0f32;
            let mut specific_hits = 0usize;
            let mut total_hits = 0usize;

            for (term, weight) in &term_weights {
                let in_title = title_and_path.contains(term.as_str());
                let in_body = body_lower.contains(term.as_str());
                if in_title || in_body {
                    total_hits += 1;
                    if !is_generic_query_word(term) {
                        specific_hits += 1;
                    }
                    matched_weight += *weight;
                    if in_title {
                        title_bonus += *weight * 0.35;
                    }
                }
            }

            if total_hits == 0 {
                continue;
            }
            // If the query has specific terms and NONE of them matched (only generic words like "設定" matched),
            // suppress false positives strongly.
            let query_has_specific = terms.iter().any(|t| !is_generic_query_word(t));
            if query_has_specific && specific_hits == 0 {
                continue;
            }

            let base_score = (matched_weight + title_bonus) / (max_possible * 1.35);
            let vendor_mult = match (&vendor_filter, &doc_brand) {
                (Some(target), Some(actual)) if target == actual => 1.25,
                (Some(_), _) if is_index => 0.90,
                (Some(_), None) => 0.72,
                _ => 1.0,
            };
            let final_score = (base_score * vendor_mult).clamp(0.0, 1.0);

            hits.push((
                final_score,
                SearchHit {
                    title: doc.title,
                    content: doc.content,
                    score: Some(final_score),
                    source: Some(doc.source),
                },
            ));
        }

        hits.sort_by(|left, right| {
            right
                .0
                .total_cmp(&left.0)
                .then_with(|| left.1.source.cmp(&right.1.source))
        });
        Ok(hits.into_iter().take(limit).map(|(_, hit)| hit).collect())
    }
}
impl SearchPort for KnowledgeStore {
    fn search<'a>(&'a self, query: &'a str, limit: usize) -> PortFuture<'a, Vec<SearchHit>> {
        Box::pin(async move { self.search_sync(query, limit).map_err(String::from) })
    }
}

/// Worker planner backed by the local Markdown knowledge base. It deliberately
/// produces a factual completion brief; presentation remains the core
/// ChatService/reporter responsibility.
pub struct KnowledgePlanner<'a> {
    store: &'a KnowledgeStore,
    limit: usize,
}
impl<'a> KnowledgePlanner<'a> {
    pub fn new(store: &'a KnowledgeStore) -> Self {
        Self { store, limit: 3 }
    }
}
impl<'a> PlannerPort for KnowledgePlanner<'a> {
    fn plan<'b>(&'b self, task: &'b TaskSnapshot) -> PortFuture<'b, PlanDecision> {
        Box::pin(async move {
            let hits = self.store.search(&task.task.goal, self.limit).await?;
            if hits.is_empty() {
                return Ok(PlanDecision::Complete {
                    brief: format!(
                        "ローカルナレッジベースに該当する資料がありませんでした。質問: {}",
                        task.task.goal
                    ),
                });
            }
            Ok(PlanDecision::Complete {
                brief: format_answer(&hits),
            })
        })
    }
}

fn format_answer(hits: &[SearchHit]) -> String {
    hits.iter()
        .enumerate()
        .map(|(index, hit)| {
            let clean = sanitize_for_display(&hit.content);
            format!("### 根拠 {}: {}\n{}", index + 1, hit.title, clean.trim())
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Strip YAML frontmatter, internal `[Context: ...]` / `[TreeLink: ...]` markers,
/// and internal `## LLM向け...` extraction rule sections before showing docs to users.
pub fn sanitize_for_display(raw: &str) -> String {
    let body = if let Some(rest) = raw.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n") {
            &rest[end + 5..]
        } else if let Some(end) = rest.find("\n---") {
            rest[end + 4..].trim_start_matches('\n')
        } else {
            raw
        }
    } else if let Some(rest) = raw.strip_prefix("---\r\n") {
        if let Some(end) = rest.find("\r\n---\r\n") {
            &rest[end + 7..]
        } else {
            raw
        }
    } else {
        raw
    };

    let mut out = Vec::new();
    let mut skip_internal_section = false;
    for line in body.lines() {
        let trimmed = line.trim();
        // Skip internal LLM-only extraction rule sections until next heading of same/higher level.
        if let Some(heading) = trimmed.strip_prefix('#') {
            let h = heading.trim_start_matches('#').trim();
            if h.contains("LLM向け")
                || h.contains("LLM用")
                || h.to_ascii_lowercase().contains("llm extraction")
            {
                skip_internal_section = true;
                continue;
            }
            if skip_internal_section {
                skip_internal_section = false;
            }
        }
        if skip_internal_section {
            continue;
        }
        if trimmed.starts_with("[Context:") || trimmed.starts_with("[TreeLink:") {
            continue;
        }
        out.push(line);
    }
    let cleaned = out.join("\n");
    cleaned.trim().to_owned()
}
fn collect_markdown(path: &Path, files: &mut Vec<PathBuf>) -> AdapterResult<()> {
    if path.is_file() {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            files.push(path.to_path_buf());
        }
        return Ok(());
    }
    for entry in
        fs::read_dir(path).map_err(|e| AdapterError::storage(format!("{}: {e}", path.display())))?
    {
        collect_markdown(
            &entry
                .map_err(|e| AdapterError::storage(e.to_string()))?
                .path(),
            files,
        )?;
    }
    Ok(())
}
fn title(raw: &str, path: &Path) -> String {
    raw.lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix('#')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .or_else(|| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .unwrap_or_else(|| "Untitled".into())
}
fn extract_vendor_context(query: &str) -> (Option<String>, String) {
    let mut cleaned = query.to_owned();
    let mut vendor = None;
    if let Some(start) = cleaned.find("[Context:") {
        if let Some(rel_end) = cleaned[start..].find(']') {
            let end = start + rel_end;
            let raw_ctx = cleaned[start + 9..end].trim();
            vendor = normalize_knowledge_brand(raw_ctx);
            cleaned.replace_range(start..=end, " ");
        }
    }
    if vendor.is_none() {
        vendor = mikomai_vendors::infer_rag_brand(&cleaned).map(str::to_owned);
    }
    (vendor, cleaned)
}

fn normalize_knowledge_brand(raw: &str) -> Option<String> {
    mikomai_vendors::normalize_brand(raw).map(str::to_owned)
}

fn infer_doc_brand(doc: &KnowledgeDocument) -> (Option<String>, bool) {
    let mut is_index = false;
    if let Some(rest) = doc.content.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n") {
            let fm = &rest[..end];
            for line in fm.lines() {
                if let Some((k, v)) = line.split_once(':') {
                    let key = k.trim();
                    let val = v.trim();
                    if key == "doc_type" && val.eq_ignore_ascii_case("openconfig_index") {
                        is_index = true;
                    }
                    if key == "brand" && !val.is_empty() {
                        if let Some(b) = normalize_knowledge_brand(val) {
                            return (Some(b), is_index);
                        }
                    }
                }
            }
        }
    }
    let norm_src = doc.source.replace('\\', "/").to_ascii_lowercase();
    if norm_src.ends_with("/index.md") {
        is_index = true;
    }
    (
        mikomai_vendors::infer_brand_from_path(&norm_src).map(str::to_owned),
        is_index,
    )
}

fn is_generic_query_word(term: &str) -> bool {
    matches!(
        term,
        "設定"
            | "設定したいです"
            | "設定をしたいです"
            | "確認"
            | "方法"
            | "手順"
            | "やり方"
            | "コマンド"
            | "運用"
            | "運用コマンド"
            | "機能"
            | "関連"
            | "状態"
            | "教えて"
            | "教えてください"
            | "どうすれば良いでしょうか"
            | "どうすればいいでしょうか"
            | "どうすればいいですか"
            | "存在しない製品"
            | "独自"
            | "context"
            | "show"
            | "config"
            | "configure"
            | "したいです"
            | "です"
            | "ます"
    )
}

fn query_terms(query: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    let mut current_is_ascii = false;
    let flush = |current: &mut String, terms: &mut Vec<String>| {
        let trimmed = current.trim_matches(|c| c == '-' || c == '_');
        if trimmed.chars().count() >= 2 {
            terms.push(trimmed.to_owned());
            if trimmed.contains('-') || trimmed.contains('_') {
                for part in trimmed.split(['-', '_']) {
                    if part.chars().count() >= 2 {
                        terms.push(part.to_owned());
                    }
                }
            }
        }
        current.clear();
    };
    for character in query.chars() {
        if character.is_ascii_alphanumeric()
            || (current_is_ascii && (character == '-' || character == '_'))
        {
            if !current.is_empty() && !current_is_ascii {
                flush(&mut current, &mut terms);
            }
            current_is_ascii = true;
            current.push(character.to_ascii_lowercase());
        } else if ('\u{3040}'..='\u{30ff}').contains(&character)
            || ('\u{4e00}'..='\u{9fff}').contains(&character)
        {
            if !current.is_empty() && current_is_ascii {
                flush(&mut current, &mut terms);
            }
            current_is_ascii = false;
            current.push(character);
        } else {
            flush(&mut current, &mut terms);
            current_is_ascii = false;
        }
    }
    flush(&mut current, &mut terms);
    terms.sort();
    terms.dedup();
    terms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_mixed_japanese_and_ascii_terms() {
        let root = std::env::temp_dir().join(format!("mikomai-knowledge-{}", uuid::Uuid::new_v4()));
        let input = root.join("input");
        let index = root.join("index");
        std::fs::create_dir_all(&input).unwrap();
        std::fs::write(
            input.join("f220.md"),
            "# F220 VLAN\nFitelnet の VLAN 設定方法。\n",
        )
        .unwrap();
        let store = KnowledgeStore::at(&index);
        assert_eq!(store.ingest(&input).unwrap(), 1);
        let hits = mikomai_core::block_on(store.search("F220のVLAN設定方法を教えて", 3)).unwrap();
        assert_eq!(hits.len(), 1);
        assert!(hits[0].content.contains("VLAN"));
        assert!(hits[0]
            .source
            .as_deref()
            .is_some_and(|s| s.ends_with("f220.md")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn planner_returns_a_cited_completion_brief() {
        let root = std::env::temp_dir().join(format!("mikomai-planner-{}", uuid::Uuid::new_v4()));
        let input = root.join("input");
        let index = root.join("index");
        std::fs::create_dir_all(&input).unwrap();
        std::fs::write(input.join("vlan.md"), "# VLAN\nuse vlan-id 10\n").unwrap();
        let store = KnowledgeStore::at(&index);
        store.ingest(&input).unwrap();
        let planner = KnowledgePlanner::new(&store);
        let decision = mikomai_core::block_on(planner.plan(&TaskSnapshot::new("VLAN"))).unwrap();
        assert!(
            matches!(decision, PlanDecision::Complete { brief } if brief.contains("根拠 1") && brief.contains("vlan-id 10"))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn infers_vendor_from_natural_language_model_and_ranks_qos_doc_first() {
        let root = std::env::temp_dir().join(format!("mikomai-qos-nl-{}", uuid::Uuid::new_v4()));
        let input = root.join("input");
        let index = root.join("index");
        let qos_dir = input.join("openconfig/qos/vendor");
        let vlan_dir = input.join("openconfig/vlan/vendor");
        std::fs::create_dir_all(&qos_dir).unwrap();
        std::fs::create_dir_all(&vlan_dir).unwrap();

        std::fs::write(
            qos_dir.join("furukawa_fitelnet.md"),
            "---\nbrand: furukawa_fitelnet\ndomain: qos\ntarget_model: F220 F221\n---\n# furukawa_fitelnet QoS\ninterface GigaEthernet 1/1\nservice-policy output policy-map-A\n",
        )
        .unwrap();
        std::fs::write(
            qos_dir.join("yamaha_cmdref.md"),
            "---\nbrand: yamaha\ndomain: qos\ntarget_model: RTX1300\n---\n# Yamaha QoS\nqueue class filter\n",
        )
        .unwrap();
        std::fs::write(
            vlan_dir.join("furukawa_fitelnet.md"),
            "---\nbrand: furukawa_fitelnet\ndomain: vlan\ntarget_model: F220\n---\n# furukawa_fitelnet VLAN\ninterface GigaEthernet 1/1\nvlan-id 10\n",
        )
        .unwrap();

        let store = KnowledgeStore::at(&index);
        store.ingest(&input).unwrap();
        let hits = mikomai_core::block_on(store.search(
            "F220でgi 1/1にQoSの設定をしたいです。どうすれば良いでしょうか？",
            3,
        ))
        .unwrap();
        assert!(!hits.is_empty());
        assert!(
            hits[0]
                .source
                .as_deref()
                .is_some_and(|s| s.ends_with("openconfig/qos/vendor/furukawa_fitelnet.md")),
            "expected FITELnet QoS doc first, got: {:?}",
            hits.iter().map(|h| &h.source).collect::<Vec<_>>()
        );
        assert!(
            hits.iter()
                .all(|h| !h.source.as_deref().unwrap_or("").contains("yamaha")),
            "unexpected Yamaha doc in F220 results"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn sanitize_for_display_strips_frontmatter_markers_and_llm_internal_rules() {
        let raw = "---\nbrand: furukawa_fitelnet\ntarget_model: F220\n---\n\n[Context: furukawa_fitelnet]\n[TreeLink: brand=yamaha path=x]\n\n## 概要\nF220 VLAN\n\n## LLM向けの推論・抽出ルール (重要)\n1. 内部指示\n\n## 設定コマンドテンプレート\n```config\ninterface GigaEthernet 1/1\n vlan-id 10\n```\n";
        let clean = sanitize_for_display(raw);
        assert!(!clean.contains("brand:"));
        assert!(!clean.contains("[Context:"));
        assert!(!clean.contains("[TreeLink:"));
        assert!(!clean.contains("LLM向け"));
        assert!(!clean.contains("内部指示"));
        assert!(clean.contains("## 概要"));
        assert!(clean.contains("## 設定コマンドテンプレート"));
        assert!(clean.contains("vlan-id 10"));
    }
}
