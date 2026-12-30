//! Compact index card projection types and deterministic title formatting
//! for DB-driven (ARTEX-based) local SLM planning.

use serde::{Deserialize, Serialize};

/// Distinguishes current, verifiable facts from historical conversation context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    /// Derived from a `valid = 1 && stale = 0` fact; eligible as `FinalAnswer` evidence.
    LiveFact,
    /// Derived from `episodic_cards`; hint only and never valid as `FinalAnswer` evidence.
    PastContext,
}

/// Compact card projected into the planner's Hot/Cold prompt layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexCard {
    pub card_id: String,
    pub kind: CardKind,
    pub subject_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anomaly_flags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    pub age_label: String,
}

impl IndexCard {
    /// Returns `true` only when this card can be cited in `FinalAnswer::supporting_fact_ids`.
    pub fn is_valid_evidence(&self) -> bool {
        self.kind == CardKind::LiveFact
    }

    pub fn has_anomalies(&self) -> bool {
        !self.anomaly_flags.is_empty()
    }
}

/// Deterministically formats a `LiveFact` index card title, always surfacing anomaly flags.
///
/// Example with anomaly:
/// `[F-104] R1 | routing(v4/v6) | 14件 | !ipv6_default_missing | 1m ago`
pub fn format_live_fact_title(
    card_id: &str,
    subject_id: &str,
    label: &str,
    metric_summary: &str,
    anomaly_flags: &[String],
    age_label: &str,
) -> String {
    let mut parts = vec![
        format!("[{card_id}] {subject_id}"),
        label.trim().to_owned(),
        metric_summary.trim().to_owned(),
    ];
    if !anomaly_flags.is_empty() {
        let formatted_flags = anomaly_flags
            .iter()
            .filter(|f| !f.trim().is_empty())
            .map(|f| {
                let trimmed = f.trim();
                if trimmed.starts_with('!') {
                    trimmed.to_owned()
                } else {
                    format!("!{trimmed}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !formatted_flags.is_empty() {
            parts.push(formatted_flags);
        }
    }
    parts.push(age_label.trim().to_owned());
    parts.join(" | ")
}

/// Deterministically formats a `PastContext` index card title.
///
/// Example:
/// `[H-012] PAST_CHAT | 198.51.100.20 | 収容ポート特定(SW-A Gi0/12) | 10m ago`
pub fn format_past_context_title(
    card_id: &str,
    subject_id: &str,
    summary: &str,
    age_label: &str,
) -> String {
    format!(
        "[{card_id}] PAST_CHAT | {} | {} | {}",
        subject_id.trim(),
        summary.trim(),
        age_label.trim()
    )
}

/// Formats an elapsed duration in seconds into a compact relative age label.
pub fn format_age_label(elapsed_secs: i64) -> String {
    if elapsed_secs < 60 {
        return format!("{}s ago", elapsed_secs.max(0));
    }
    let mins = elapsed_secs / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    let days = hours / 24;
    format!("{days}d ago")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_live_fact_title_with_and_without_anomalies() {
        let with_flag = format_live_fact_title(
            "F-104",
            "R1",
            "routing(v4/v6)",
            "14件",
            &["ipv6_default_missing".into()],
            "1m ago",
        );
        assert_eq!(
            with_flag,
            "[F-104] R1 | routing(v4/v6) | 14件 | !ipv6_default_missing | 1m ago"
        );

        let already_prefixed = format_live_fact_title(
            "F-105",
            "R1",
            "routing(v4/v6)",
            "14件",
            &["!ipv6_default_missing".into()],
            "1m ago",
        );
        assert_eq!(
            already_prefixed,
            "[F-105] R1 | routing(v4/v6) | 14件 | !ipv6_default_missing | 1m ago"
        );

        let without_flag = format_live_fact_title("F-106", "R1", "arp", "8件", &[], "2m ago");
        assert_eq!(without_flag, "[F-106] R1 | arp | 8件 | 2m ago");
    }

    #[test]
    fn formats_past_context_title_with_rfc_doc_ip() {
        let title = format_past_context_title(
            "H-012",
            "198.51.100.20",
            "収容ポート特定(SW-A Gi0/12)",
            "10m ago",
        );
        assert_eq!(
            title,
            "[H-012] PAST_CHAT | 198.51.100.20 | 収容ポート特定(SW-A Gi0/12) | 10m ago"
        );
    }

    #[test]
    fn only_live_fact_is_valid_evidence() {
        let live = IndexCard {
            card_id: "F-1".into(),
            kind: CardKind::LiveFact,
            subject_id: "R1".into(),
            title: "[F-1] R1 | arp | 3件 | 10s ago".into(),
            anomaly_flags: Vec::new(),
            body: Some("{}".into()),
            age_label: "10s ago".into(),
        };
        let past = IndexCard {
            card_id: "H-1".into(),
            kind: CardKind::PastContext,
            subject_id: "198.51.100.20".into(),
            title: "[H-1] PAST_CHAT | 198.51.100.20 | old | 10m ago".into(),
            anomaly_flags: Vec::new(),
            body: None,
            age_label: "10m ago".into(),
        };
        assert!(live.is_valid_evidence());
        assert!(!past.is_valid_evidence());
    }

    #[test]
    fn formats_age_labels() {
        assert_eq!(format_age_label(-5), "0s ago");
        assert_eq!(format_age_label(45), "45s ago");
        assert_eq!(format_age_label(125), "2m ago");
        assert_eq!(format_age_label(7200), "2h ago");
        assert_eq!(format_age_label(172_800), "2d ago");
    }
}
