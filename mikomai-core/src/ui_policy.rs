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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HistoryTurnInput {
    pub is_user: bool,
    pub non_empty: bool,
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

    if query.is_empty() || "localhost".contains(&lowered_query) || localhost_label.contains(query) {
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

/// Select message indices belonging to the last `turn_limit` user turns (typed wrapper for FFI).
pub fn select_history_turn_indices(entries: &[HistoryTurnInput], turn_limit: usize) -> Vec<u32> {
    let pairs: Vec<(bool, bool)> = entries
        .iter()
        .map(|entry| (entry.is_user, entry.non_empty))
        .collect();
    select_history_indices(&pairs, turn_limit)
        .into_iter()
        .filter_map(|i| u32::try_from(i).ok())
        .collect()
}

/// Extract `@mention` hostnames and IPv4 addresses from prompt text, preserving first-seen order.
pub fn extract_recent_host_candidates(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'.' | b'-'))
            {
                end += 1;
            }
            if end > start {
                let candidate = &text[start..end];
                if seen.insert(candidate.to_owned()) {
                    out.push(candidate.to_owned());
                }
                i = end;
                continue;
            }
        }
        if bytes[i].is_ascii_digit()
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
        {
            let start = i;
            let mut end = i;
            let mut octets = 0usize;
            let mut valid = true;
            while octets < 4 {
                let oct_start = end;
                while end < bytes.len() && bytes[end].is_ascii_digit() && end - oct_start < 3 {
                    end += 1;
                }
                if end == oct_start {
                    valid = false;
                    break;
                }
                octets += 1;
                if octets < 4 {
                    if end < bytes.len() && bytes[end] == b'.' {
                        end += 1;
                    } else {
                        valid = false;
                        break;
                    }
                }
            }
            let at_boundary =
                end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
            if valid && octets == 4 && at_boundary {
                let candidate = &text[start..end];
                if seen.insert(candidate.to_owned()) {
                    out.push(candidate.to_owned());
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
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
        let typed: Vec<HistoryTurnInput> = entries
            .iter()
            .map(|&(is_user, non_empty)| HistoryTurnInput { is_user, non_empty })
            .collect();
        assert_eq!(select_history_turn_indices(&typed, 1), vec![2, 4]);
    }

    #[test]
    fn extract_recent_host_candidates_dedupes_mentions_and_ipv4() {
        let extracted =
            extract_recent_host_candidates("ping @router-core and 198.51.100.1 then 198.51.100.1");
        assert_eq!(extracted, vec!["router-core", "198.51.100.1"]);
        assert!(extract_recent_host_candidates("no hosts here").is_empty());
    }
}
