//! Shared cross-platform UI policy helpers (canonical source for Swift and C# UIs).
//!
//! Keeps host suggestion ordering, recent-host deduplication, chat turn selection,
//! and minimum selection-row height rules in Rust so macOS and Windows do not drift.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Minimum clickable row height for history and list selection rows (AGENTS.md).
pub const MINIMUM_SELECTION_ROW_HEIGHT_PT: f64 = 36.0;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HostSuggestionEntry {
    pub hostname: String,
    pub ip: String,
}

/// Filter and order `@`-mention host suggestions across localhost, saved devices, and recent IPs.
pub fn suggest_hosts(
    query: &str,
    available_hosts: &[HostSuggestionEntry],
    recent_ips: &[String],
    localhost_label: &str,
    past_ips_label: &str,
) -> Vec<HostSuggestionEntry> {
    let lowered_query = query.to_ascii_lowercase();
    let mut suggestions = Vec::new();
    let mut seen_ips: HashSet<String> = HashSet::new();

    if query.is_empty()
        || "localhost".contains(&lowered_query)
        || localhost_label.contains(query)
    {
        suggestions.push(HostSuggestionEntry {
            hostname: "localhost".to_owned(),
            ip: localhost_label.to_owned(),
        });
        seen_ips.insert("127.0.0.1".to_owned());
        seen_ips.insert("localhost".to_owned());
    }

    for host in available_hosts {
        if host.hostname != "localhost"
            && (query.is_empty()
                || host.hostname.to_ascii_lowercase().contains(&lowered_query)
                || host.ip.contains(query))
        {
            suggestions.push(host.clone());
        }
        seen_ips.insert(host.ip.clone());
    }

    for ip in recent_ips {
        let matches = query.is_empty()
            || ip.to_ascii_lowercase().contains(&lowered_query)
            || past_ips_label.contains(query);
        if matches && seen_ips.insert(ip.clone()) {
            suggestions.push(HostSuggestionEntry {
                hostname: ip.clone(),
                ip: past_ips_label.to_owned(),
            });
        }
    }

    suggestions
}

/// Prepend new hosts, deduplicate preserving first occurrence, and clamp to `limit`.
pub fn update_recent_hosts(hosts: &[String], current: &[String], limit: usize) -> Vec<String> {
    if hosts.is_empty() || limit == 0 {
        return if hosts.is_empty() {
            current.to_vec()
        } else {
            Vec::new()
        };
    }
    let mut seen = HashSet::new();
    hosts
        .iter()
        .chain(current.iter())
        .filter(|h| seen.insert((*h).clone()))
        .take(limit)
        .cloned()
        .collect()
}

/// Select message indices belonging to the last `turn_limit` user turns (skipping blank entries).
pub fn select_history_indices(entries: &[(bool, bool)], turn_limit: usize) -> Vec<usize> {
    if turn_limit == 0 || entries.is_empty() {
        return Vec::new();
    }
    let user_starts: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, &(is_user, _))| is_user.then_some(i))
        .collect();
    if user_starts.is_empty() {
        return Vec::new();
    }
    let keep = turn_limit.min(user_starts.len());
    let start_index = user_starts[user_starts.len() - keep];
    entries
        .iter()
        .enumerate()
        .skip(start_index)
        .filter_map(|(i, &(_, non_empty))| non_empty.then_some(i))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_hosts_deduplicates_localhost_and_recent_ips() {
        let hosts = vec![
            HostSuggestionEntry {
                hostname: "rtr-01".into(),
                ip: "192.0.2.1".into(),
            },
            HostSuggestionEntry {
                hostname: "localhost".into(),
                ip: "127.0.0.1".into(),
            },
        ];
        let recent = vec!["192.0.2.1".into(), "192.0.2.9".into(), "127.0.0.1".into()];
        let out = suggest_hosts("", &hosts, &recent, "このPC", "過去のIP");
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].hostname, "localhost");
        assert_eq!(out[1].hostname, "rtr-01");
        assert_eq!(out[2].hostname, "192.0.2.9");
    }

    #[test]
    fn update_recent_hosts_prepends_dedupes_and_limits() {
        let updated = update_recent_hosts(
            &["10.0.0.2".into(), "10.0.0.1".into()],
            &["10.0.0.1".into(), "10.0.0.3".into()],
            2,
        );
        assert_eq!(updated, vec!["10.0.0.2", "10.0.0.1"]);
    }

    #[test]
    fn select_history_indices_keeps_last_n_user_turns_and_skips_blanks() {
        // (is_user, non_empty)
        let entries = vec![
            (true, true),   // 0 turn 1
            (false, true),  // 1
            (true, true),   // 2 turn 2
            (false, false), // 3 blank
            (false, true),  // 4
        ];
        assert_eq!(select_history_indices(&entries, 1), vec![2, 4]);
        assert_eq!(select_history_indices(&entries, 0), Vec::<usize>::new());
    }
}
