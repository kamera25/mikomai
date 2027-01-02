//! Deterministic date, duration, and uptime milestone calculations for local SLMs.
use chrono::{
    DateTime, Days, FixedOffset, Local, Months, NaiveDate, NaiveDateTime, Offset, TimeZone,
};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UptimeMilestoneSummary {
    pub device: Option<String>,
    pub observed_uptime: String,
    pub observed_uptime_secs: i64,
    pub boot_time: Option<DateTime<FixedOffset>>,
    pub reference_time: DateTime<FixedOffset>,
    pub target_label: String,
    pub target_secs: i64,
    pub remaining_secs: i64,
    pub target_datetime: DateTime<FixedOffset>,
}

fn weekday_jp(dt: DateTime<FixedOffset>) -> &'static str {
    use chrono::Datelike;
    match dt.weekday() {
        chrono::Weekday::Mon => "月曜日",
        chrono::Weekday::Tue => "火曜日",
        chrono::Weekday::Wed => "水曜日",
        chrono::Weekday::Thu => "木曜日",
        chrono::Weekday::Fri => "金曜日",
        chrono::Weekday::Sat => "土曜日",
        chrono::Weekday::Sun => "日曜日",
    }
}

fn naive_weekday_jp(date: NaiveDate) -> &'static str {
    use chrono::Datelike;
    match date.weekday() {
        chrono::Weekday::Mon => "月曜日",
        chrono::Weekday::Tue => "火曜日",
        chrono::Weekday::Wed => "水曜日",
        chrono::Weekday::Thu => "木曜日",
        chrono::Weekday::Fri => "金曜日",
        chrono::Weekday::Sat => "土曜日",
        chrono::Weekday::Sun => "日曜日",
    }
}

pub(crate) fn format_duration_jp(total_secs: i64) -> String {
    let abs = total_secs.unsigned_abs();
    let days = abs / 86_400;
    let rem = abs % 86_400;
    let hours = rem / 3_600;
    let mins = (rem % 3_600) / 60;
    let secs = rem % 60;
    if days > 0 {
        format!("{days}日 {hours}時間{mins}分{secs}秒")
    } else if hours > 0 {
        format!("{hours}時間{mins}分{secs}秒")
    } else if mins > 0 {
        format!("{mins}分{secs}秒")
    } else {
        format!("{secs}秒")
    }
}

pub(crate) fn format_datetime_jp(dt: DateTime<FixedOffset>) -> String {
    format!(
        "{} ({}・{})",
        dt.format("%Y年%-m月%-d日 %H:%M:%S"),
        dt.format("%:z"),
        weekday_jp(dt)
    )
}

fn format_datetime_slash(dt: DateTime<FixedOffset>) -> String {
    dt.format("%Y/%m/%d %H:%M:%S %:z").to_string()
}

/// Parses device timestamps such as `"2025/05/08 15:01:16 +09:00"` or RFC3339 strings.
pub(crate) fn parse_system_datetime(raw: &str) -> Option<DateTime<FixedOffset>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt);
    }
    for fmt in [
        "%Y/%m/%d %H:%M:%S %:z",
        "%Y/%m/%d %H:%M:%S %z",
        "%Y-%m-%d %H:%M:%S %:z",
        "%Y-%m-%d %H:%M:%S %z",
    ] {
        if let Ok(dt) = DateTime::parse_from_str(trimmed, fmt) {
            return Some(dt);
        }
    }
    for fmt in ["%Y/%m/%d %H:%M:%S", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            let offset = Local::now().offset().fix();
            return offset.from_local_datetime(&naive).single();
        }
    }
    None
}

/// Parses uptime strings across Yamaha (`"602日 03:29:38"`), Cisco, and generic formats into seconds.
pub(crate) fn parse_uptime_seconds(raw: &str) -> Option<i64> {
    static HMS_RE: OnceLock<Regex> = OnceLock::new();
    static COMP_RE: OnceLock<Regex> = OnceLock::new();

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let hms_re = HMS_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:(\d+)\s*(?:日|days?)\s*,?\s*)?\b(\d{1,2}):(\d{2}):(\d{2})\b")
            .expect("valid uptime hms regex")
    });
    if let Some(caps) = hms_re.captures(trimmed) {
        let days: i64 = caps
            .get(1)
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        let hours: i64 = caps.get(2)?.as_str().parse().ok()?;
        let mins: i64 = caps.get(3)?.as_str().parse().ok()?;
        let secs: i64 = caps.get(4)?.as_str().parse().ok()?;
        if hours < 24 && mins < 60 && secs < 60 {
            return Some(days * 86_400 + hours * 3_600 + mins * 60 + secs);
        }
    }

    let comp_re = COMP_RE.get_or_init(|| {
        Regex::new(r"(?i)(\d+)\s*(years?|yrs?|y|年|weeks?|wks?|w|週間?|days?|d|日|hours?|hrs?|h|時間|minutes?|mins?|m|分|seconds?|secs?|s|秒)")
            .expect("valid uptime component regex")
    });
    let mut total: i64 = 0;
    let mut matched = false;
    for caps in comp_re.captures_iter(trimmed) {
        let val: i64 = match caps.get(1).and_then(|m| m.as_str().parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        let unit = caps.get(2).map(|m| m.as_str().to_ascii_lowercase())?;
        let mult = match unit.as_str() {
            "year" | "years" | "yr" | "yrs" | "y" | "年" => 365 * 86_400,
            "week" | "weeks" | "wk" | "wks" | "w" | "週" | "週間" => 7 * 86_400,
            "day" | "days" | "d" | "日" => 86_400,
            "hour" | "hours" | "hr" | "hrs" | "h" | "時間" => 3_600,
            "minute" | "minutes" | "min" | "mins" | "m" | "分" => 60,
            "second" | "seconds" | "sec" | "secs" | "s" | "秒" => 1,
            _ => continue,
        };
        matched = true;
        total = total.saturating_add(val.saturating_mul(mult));
    }
    matched.then_some(total)
}

/// Extracts a target uptime milestone `(target_secs, label)` from an uptime milestone question.
fn parse_uptime_target(goal: &str, history: &str) -> Option<(i64, String)> {
    static TARGET_RE: OnceLock<Regex> = OnceLock::new();
    let goal_lower = goal.to_lowercase();
    let history_lower = history.to_lowercase();
    let mentions_uptime = ["uptime", "稼働時間", "連続稼働", "起動時間", "起動から"]
        .iter()
        .any(|kw| goal_lower.contains(kw) || history_lower.contains(kw));
    let asks_milestone = [
        "になる",
        "となる",
        "到達",
        "達する",
        "迎える",
        "超える",
        "まで",
        "あと",
        "いつ",
        "when",
        "reach",
        "hit",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));

    if !mentions_uptime || !asks_milestone {
        return None;
    }

    let re = TARGET_RE.get_or_init(|| {
        Regex::new(r"(?i)(\d{1,7})\s*(日間|日|days?|週間?|weeks?|時間|hours?|hrs?)")
            .expect("valid uptime target regex")
    });

    let mut preferred: Option<(i64, String)> = None;
    let mut fallback: Option<(i64, String)> = None;
    for caps in re.captures_iter(goal) {
        let full = caps.get(0)?;
        let n: i64 = caps.get(1)?.as_str().parse().ok()?;
        if n <= 0 {
            continue;
        }
        let unit = caps.get(2)?.as_str().to_ascii_lowercase();
        let after = &goal[full.end()..];
        let trimmed_after = after.trim_start();
        if trimmed_after.starts_with('前') || trimmed_after.starts_with("ago") {
            continue;
        }
        let (secs, label) = if unit.starts_with('日') || unit.starts_with("day") {
            if n > 100_000 {
                continue;
            }
            (n * 86_400, format!("{n}日"))
        } else if unit.starts_with('週') || unit.starts_with("week") {
            if n > 20_000 {
                continue;
            }
            (n * 7 * 86_400, format!("{n}週間"))
        } else {
            if n > 2_000_000 {
                continue;
            }
            (n * 3_600, format!("{n}時間"))
        };

        let is_target_clause = [
            "になる",
            "となる",
            "に到達",
            "に達する",
            "を迎える",
            "を超える",
            "まで",
        ]
        .iter()
        .any(|suffix| trimmed_after.starts_with(suffix));
        if is_target_clause {
            preferred = Some((secs, label));
        } else if fallback.as_ref().is_none_or(|(prev, _)| secs > *prev) {
            fallback = Some((secs, label));
        }
    }
    preferred.or(fallback)
}

#[derive(Debug, Clone)]
struct SystemTimingRecord {
    device: Option<String>,
    boot_time: Option<DateTime<FixedOffset>>,
    current_datetime: Option<DateTime<FixedOffset>>,
    collected_at: Option<DateTime<FixedOffset>>,
    uptime_raw: Option<String>,
    uptime_secs: Option<i64>,
}

fn extract_timing_from_value(
    val: &serde_json::Value,
    fallback_device: Option<&str>,
) -> Option<SystemTimingRecord> {
    let obj = val.as_object()?;
    let collected_at = obj
        .get("metadata")
        .and_then(|m| m.get("collected_at"))
        .and_then(serde_json::Value::as_str)
        .and_then(parse_system_datetime);
    let meta_device = obj
        .get("metadata")
        .and_then(|m| m.get("source_device"))
        .and_then(serde_json::Value::as_str)
        .or_else(|| obj.get("device_name").and_then(serde_json::Value::as_str));

    if let Some(sys_val) = obj.get("system") {
        let sys_obj = if let Some(arr) = sys_val.as_array() {
            arr.first().and_then(serde_json::Value::as_object)
        } else {
            sys_val.as_object()
        };
        if let Some(sys) = sys_obj {
            let boot_time = sys
                .get("boot_time")
                .and_then(serde_json::Value::as_str)
                .and_then(parse_system_datetime);
            let current_datetime = sys
                .get("current_datetime")
                .and_then(serde_json::Value::as_str)
                .and_then(parse_system_datetime);
            let uptime_raw = sys
                .get("uptime")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let uptime_secs = uptime_raw.as_deref().and_then(parse_uptime_seconds);
            if boot_time.is_some() || uptime_secs.is_some() {
                let device = sys
                    .get("name")
                    .or_else(|| sys.get("hostname"))
                    .and_then(serde_json::Value::as_str)
                    .or(meta_device)
                    .or(fallback_device)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                return Some(SystemTimingRecord {
                    device,
                    boot_time,
                    current_datetime,
                    collected_at,
                    uptime_raw,
                    uptime_secs,
                });
            }
        }
    }

    // Handle `read_fact` evidence whose snapshot payloads embed the canonical system JSON.
    if let Some(snapshots) = obj.get("snapshots").and_then(serde_json::Value::as_array) {
        let fact_device = obj
            .get("fact")
            .and_then(|f| f.get("subject_id"))
            .and_then(serde_json::Value::as_str)
            .or(fallback_device);
        for snap in snapshots {
            if let Some(payload_str) = snap.get("payload_json").and_then(serde_json::Value::as_str)
            {
                if let Ok(inner) = serde_json::from_str::<serde_json::Value>(payload_str) {
                    if let Some(record) = extract_timing_from_value(&inner, fact_device) {
                        return Some(record);
                    }
                }
            }
        }
    }

    None
}

pub(crate) fn extract_uptime_milestone_summary(
    goal: &str,
    history: &str,
    evidence: &[crate::Evidence],
) -> Option<UptimeMilestoneSummary> {
    let (target_secs, target_label) = parse_uptime_target(goal, history)?;
    let mut timing: Option<SystemTimingRecord> = None;
    for item in evidence.iter().rev() {
        if item.source.success == Some(false) {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&item.content) {
            if let Some(found) = extract_timing_from_value(&val, item.source.target.as_deref()) {
                timing = Some(found);
                break;
            }
        }
    }
    let rec = timing?;
    let now_fixed = Local::now().fixed_offset();
    let offset = rec
        .boot_time
        .map(|d| *d.offset())
        .or_else(|| rec.current_datetime.map(|d| *d.offset()))
        .unwrap_or_else(|| *now_fixed.offset());

    let reference_time = rec
        .current_datetime
        .or_else(|| rec.collected_at.map(|d| d.with_timezone(&offset)))
        .unwrap_or_else(|| now_fixed.with_timezone(&offset));

    let (observed_uptime_secs, target_datetime) = if let Some(boot) = rec.boot_time {
        let up_secs = rec
            .uptime_secs
            .unwrap_or_else(|| (reference_time - boot).num_seconds().max(0));
        let target_dt = boot + chrono::Duration::seconds(target_secs);
        (up_secs, target_dt)
    } else {
        let up_secs = rec.uptime_secs?;
        let remaining = target_secs - up_secs;
        let target_dt = reference_time + chrono::Duration::seconds(remaining);
        (up_secs, target_dt)
    };

    let remaining_secs = target_secs - observed_uptime_secs;
    let observed_uptime = rec
        .uptime_raw
        .unwrap_or_else(|| format_duration_jp(observed_uptime_secs));

    Some(UptimeMilestoneSummary {
        device: rec.device,
        observed_uptime,
        observed_uptime_secs,
        boot_time: rec.boot_time,
        reference_time,
        target_label,
        target_secs,
        remaining_secs,
        target_datetime,
    })
}

pub(crate) fn format_uptime_milestone_prompt_hint(summary: &UptimeMilestoneSummary) -> String {
    let device = summary.device.as_deref().unwrap_or("target device");
    let boot_clause = summary
        .boot_time
        .map(|b| format!("; boot_time: {}", format_datetime_slash(b)))
        .unwrap_or_default();
    let remaining_line = if summary.remaining_secs > 0 {
        format!(
            "- Remaining duration from observed time: {}",
            format_duration_jp(summary.remaining_secs)
        )
    } else if summary.remaining_secs == 0 {
        "- Status: exactly reached at observed time".to_string()
    } else {
        format!(
            "- Status: already exceeded by {}",
            format_duration_jp(-summary.remaining_secs)
        )
    };
    format!(
        "\nUptime milestone calculation note (pre-computed deterministically; DO NOT recalculate dates/durations yourself, and IGNORE any conflicting date or duration in Completion notes):\n- Device: {device}\n- Observed uptime: {} (at {}{boot_clause})\n- Target uptime: {}\n{remaining_line}\n- Exact target date/time: {} ({})\nState this exact target date/time and remaining duration clearly in Japanese.",
        summary.observed_uptime,
        format_datetime_slash(summary.reference_time),
        summary.target_label,
        format_datetime_jp(summary.target_datetime),
        summary.target_datetime.format("%Y/%m/%d %H:%M:%S"),
    )
}

fn extract_dates_from_text(text: &str) -> Vec<NaiveDate> {
    static YMD_RE: OnceLock<Regex> = OnceLock::new();
    static MD_JP_RE: OnceLock<Regex> = OnceLock::new();

    let mut dates = Vec::new();
    let ymd_re = YMD_RE.get_or_init(|| {
        Regex::new(r"(\d{4})\s*(?:年|[/-])\s*(\d{1,2})\s*(?:月|[/-])\s*(\d{1,2})\s*日?")
            .expect("valid ymd regex")
    });
    let mut covered_ranges = Vec::new();
    for caps in ymd_re.captures_iter(text) {
        if let (Some(full), Some(y), Some(m), Some(d)) =
            (caps.get(0), caps.get(1), caps.get(2), caps.get(3))
        {
            if let (Ok(yr), Ok(mo), Ok(dy)) = (
                y.as_str().parse::<i32>(),
                m.as_str().parse::<u32>(),
                d.as_str().parse::<u32>(),
            ) {
                if let Some(date) = NaiveDate::from_ymd_opt(yr, mo, dy) {
                    dates.push(date);
                    covered_ranges.push(full.start()..full.end());
                }
            }
        }
    }

    let md_jp_re = MD_JP_RE
        .get_or_init(|| Regex::new(r"(\d{1,2})\s*月\s*(\d{1,2})\s*日").expect("valid md jp regex"));
    for caps in md_jp_re.captures_iter(text) {
        let Some(full) = caps.get(0) else {
            continue;
        };
        if covered_ranges
            .iter()
            .any(|r| full.start() >= r.start && full.end() <= r.end)
        {
            continue;
        }
        if let (Some(m), Some(d)) = (caps.get(1), caps.get(2)) {
            if let (Ok(mo), Ok(dy)) = (m.as_str().parse::<u32>(), d.as_str().parse::<u32>()) {
                // Use target year or reference year when year is omitted.
                if let Some(date) = NaiveDate::from_ymd_opt(0, mo, dy) {
                    dates.push(date);
                }
            }
        }
    }
    dates
}

fn date_matches_target(candidate: NaiveDate, target: NaiveDate) -> bool {
    use chrono::Datelike;
    if candidate.year() == 0 {
        candidate.month() == target.month() && candidate.day() == target.day()
    } else {
        candidate == target
    }
}

fn text_has_conflicting_remaining_hours(text: &str, remaining_secs: i64) -> bool {
    static REM_HOURS_RE: OnceLock<Regex> = OnceLock::new();
    if remaining_secs <= 0 {
        return false;
    }
    let abs = remaining_secs.unsigned_abs();
    let expected_days = abs / 86_400;
    let expected_hours = (abs % 86_400) / 3_600;
    let rounded_hours = if (abs % 3_600) >= 1_800 {
        expected_hours + 1
    } else {
        expected_hours
    };
    let re = REM_HOURS_RE.get_or_init(|| {
        Regex::new(r"(\d+)\s*日(?:間)?(?:\s*と\s*|\s+)(\d+)\s*時間").expect("valid rem hours regex")
    });
    for caps in re.captures_iter(text) {
        let Some(d) = caps.get(1).and_then(|m| m.as_str().parse::<u64>().ok()) else {
            continue;
        };
        let Some(h) = caps.get(2).and_then(|m| m.as_str().parse::<u64>().ok()) else {
            continue;
        };
        if d != expected_days || (h != expected_hours && h != rounded_hours) {
            return true;
        }
    }
    false
}

pub(crate) fn brief_conflicts_with_uptime_summary(
    brief: &str,
    summary: &UptimeMilestoneSummary,
) -> bool {
    if brief.trim().is_empty() {
        return false;
    }
    let target_date = summary.target_datetime.date_naive();
    let ref_date = summary.reference_time.date_naive();
    let boot_date = summary.boot_time.map(|b| b.date_naive());
    let dates = extract_dates_from_text(brief);
    let has_unexpected_date = dates.iter().any(|&d| {
        !date_matches_target(d, target_date)
            && !date_matches_target(d, ref_date)
            && boot_date.is_none_or(|bd| !date_matches_target(d, bd))
    });
    has_unexpected_date || text_has_conflicting_remaining_hours(brief, summary.remaining_secs)
}

fn goal_requests_non_uptime_info(goal: &str) -> bool {
    let lower = goal.to_lowercase();
    [
        "cpu",
        "メモリ",
        "memory",
        "バージョン",
        "version",
        "モデル",
        "model",
        "シリアル",
        "serial",
        "interface",
        "インターフェース",
        "ポート",
        "port",
        "vlan",
        "ルーティング",
        "route",
        "arp",
        "ndp",
        "設定",
        "config",
        "ping",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn format_deterministic_uptime_answer(summary: &UptimeMilestoneSummary) -> String {
    let device = summary.device.as_deref().unwrap_or("対象機器");
    let target_dt_str = format_datetime_jp(summary.target_datetime);
    let ref_dt_str = format_datetime_slash(summary.reference_time);
    let boot_part = summary
        .boot_time
        .map(|b| format!(" / 起動時刻: `{}`", format_datetime_slash(b)))
        .unwrap_or_default();

    if summary.remaining_secs > 0 {
        let rem_str = format_duration_jp(summary.remaining_secs);
        format!(
            "{device} の稼働時間（uptime）が {} に到達するのは **{}** です。\n\n- 観測時点の稼働時間: `{}`（観測時刻: `{}`{boot_part}）\n- {} までの残り時間: **{}**",
            summary.target_label,
            target_dt_str,
            summary.observed_uptime,
            ref_dt_str,
            summary.target_label,
            rem_str,
        )
    } else if summary.remaining_secs == 0 {
        format!(
            "{device} の稼働時間（uptime）は観測時点（`{}`）でちょうど **{}** に到達しています（観測値: `{}`{boot_part}）。",
            ref_dt_str, summary.target_label, summary.observed_uptime
        )
    } else {
        let over_str = format_duration_jp(-summary.remaining_secs);
        format!(
            "{device} の稼働時間（uptime）はすでに {} を経過しています（達成日時: **{}**、観測時点より {} 前）。\n\n- 観測時点の稼働時間: `{}`（観測時刻: `{}`{boot_part}）",
            summary.target_label,
            target_dt_str,
            over_str,
            summary.observed_uptime,
            ref_dt_str,
        )
    }
}

/// Ensures uptime milestone answers report the exact deterministically computed
/// target datetime and remaining duration rather than local-SLM arithmetic errors.
pub(crate) fn apply_uptime_milestone_postprocess(
    answer: String,
    summary: &UptimeMilestoneSummary,
    goal: &str,
) -> String {
    let target_date = summary.target_datetime.date_naive();
    let ref_date = summary.reference_time.date_naive();
    let boot_date = summary.boot_time.map(|b| b.date_naive());
    let dates = extract_dates_from_text(&answer);
    let has_target_date = dates.iter().any(|&d| date_matches_target(d, target_date));
    let has_unexpected_date = dates.iter().any(|&d| {
        !date_matches_target(d, target_date)
            && !date_matches_target(d, ref_date)
            && boot_date.is_none_or(|bd| !date_matches_target(d, bd))
    });
    let has_wrong_remaining = text_has_conflicting_remaining_hours(&answer, summary.remaining_secs);

    if has_target_date && !has_unexpected_date && !has_wrong_remaining {
        return answer;
    }

    let deterministic = format_deterministic_uptime_answer(summary);
    if goal_requests_non_uptime_info(goal) {
        format!("{answer}\n\n【稼働時間到達予測補足】\n{deterministic}")
    } else {
        deterministic
    }
}

/// Computes a calendar reference hint when a user asks for a date N days/weeks/months/years
/// after or before today (or an explicit YYYY-MM-DD / YYYY年M月D日 base date).
pub(crate) fn extract_relative_date_hint_at(
    question: &str,
    now: DateTime<FixedOffset>,
) -> Option<String> {
    static EXPLICIT_DATE_RE: OnceLock<Regex> = OnceLock::new();
    static OFFSET_RE: OnceLock<Regex> = OnceLock::new();

    let offset_re = OFFSET_RE.get_or_init(|| {
        Regex::new(r"(\d{1,5})\s*(日間|日|週間?|か月|ヶ月|カ月|年)\s*(後|先|前)")
            .expect("valid relative date offset regex")
    });
    let mut results = Vec::new();

    let explicit_re = EXPLICIT_DATE_RE.get_or_init(|| {
        Regex::new(r"(\d{4})\s*(?:年|[/-])\s*(\d{1,2})\s*(?:月|[/-])\s*(\d{1,2})\s*日?")
            .expect("valid explicit date regex")
    });
    let base_date = explicit_re
        .captures(question)
        .and_then(|caps| {
            let y: i32 = caps.get(1)?.as_str().parse().ok()?;
            let m: u32 = caps.get(2)?.as_str().parse().ok()?;
            let d: u32 = caps.get(3)?.as_str().parse().ok()?;
            NaiveDate::from_ymd_opt(y, m, d)
        })
        .unwrap_or_else(|| now.date_naive());

    for caps in offset_re.captures_iter(question) {
        let Some(amount) = caps.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) else {
            continue;
        };
        if amount == 0 || amount > 50_000 {
            continue;
        }
        let unit = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let dir = caps.get(3).map(|m| m.as_str()).unwrap_or("後");
        let is_past = dir == "前";
        let target = if unit.starts_with('日') {
            let delta = Days::new(u64::from(amount));
            if is_past {
                base_date.checked_sub_days(delta)
            } else {
                base_date.checked_add_days(delta)
            }
        } else if unit.starts_with('週') {
            let delta = Days::new(u64::from(amount) * 7);
            if is_past {
                base_date.checked_sub_days(delta)
            } else {
                base_date.checked_add_days(delta)
            }
        } else if unit.ends_with('月') {
            let delta = Months::new(amount);
            if is_past {
                base_date.checked_sub_months(delta)
            } else {
                base_date.checked_add_months(delta)
            }
        } else if unit == "年" {
            let delta = Months::new(amount.saturating_mul(12));
            if is_past {
                base_date.checked_sub_months(delta)
            } else {
                base_date.checked_add_months(delta)
            }
        } else {
            None
        };
        if let Some(target_date) = target {
            results.push(format!(
                "{amount}{unit}{dir} (from {}) = {} ({}, {})",
                base_date.format("%Y-%m-%d"),
                target_date.format("%Y-%m-%d"),
                target_date.format("%Y年%-m月%-d日"),
                naive_weekday_jp(target_date),
            ));
        }
    }

    if results.is_empty() {
        None
    } else {
        Some(format!(
            "Calendar calculation note (do NOT cite this note in 【出典: ...】; use these exact dates instead of mental math): {}",
            results.join("; ")
        ))
    }
}

pub fn extract_relative_date_hint(question: &str) -> Option<String> {
    extract_relative_date_hint_at(question, Local::now().fixed_offset())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TaskSnapshot;

    #[test]
    fn computes_exact_yamaha_uptime_milestone_and_corrects_wrong_slm_answer() {
        let mut task = TaskSnapshot::new("uptimeが700日になるのはいつ？");
        task.evidence.push(crate::Evidence::from_tool(
            r#"{"metadata":{"collected_at":"2026-12-31T09:30:54.972663+00:00","os_type":"yamaha","resource":"system","source_device":"NakaokuGW"},"system":[{"boot_time":"2025/05/08 15:01:16 +09:00","current_datetime":"2026/12/31 18:30:54 +09:00","model":"NVR510","name":"NakaokuGW","uptime":"602日 03:29:38"}]}"#,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));

        let summary = extract_uptime_milestone_summary(&task.task.goal, "", &task.evidence)
            .expect("uptime milestone summary");
        assert_eq!(summary.device.as_deref(), Some("NakaokuGW"));
        assert_eq!(summary.target_label, "700日");
        assert_eq!(
            summary
                .target_datetime
                .format("%Y-%m-%d %H:%M:%S %:z")
                .to_string(),
            "2027-04-08 15:01:16 +09:00"
        );
        assert_eq!(
            format_duration_jp(summary.remaining_secs),
            "97日 20時間30分22秒"
        );

        let wrong_brief = "現在の稼働時間（602日 03:29:38）から、あと約97日と14時間が必要なため、2027年5月15日頃になります。";
        assert!(brief_conflicts_with_uptime_summary(wrong_brief, &summary));

        let fixed =
            apply_uptime_milestone_postprocess(wrong_brief.to_string(), &summary, &task.task.goal);
        assert!(fixed.contains("2027年4月8日 15:01:16"), "{fixed}");
        assert!(fixed.contains("97日 20時間30分22秒"), "{fixed}");
        assert!(!fixed.contains("2027年5月15日"), "{fixed}");
        assert!(!fixed.contains("14時間"), "{fixed}");
    }

    #[test]
    fn preserves_accurate_slm_answer_without_duplicating() {
        let mut task = TaskSnapshot::new("uptimeが700日になるのはいつ？");
        task.evidence.push(crate::Evidence::from_tool(
            r#"{"system":[{"boot_time":"2025/05/08 15:01:16 +09:00","current_datetime":"2026/12/31 18:30:54 +09:00","name":"NakaokuGW","uptime":"602日 03:29:38"}]}"#,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        let summary =
            extract_uptime_milestone_summary(&task.task.goal, "", &task.evidence).unwrap();
        let accurate = "NakaokuGWの稼働時間が700日に達するのは2027年4月8日 15:01:16（木曜日）です。残り97日 20時間30分22秒です。";
        let out =
            apply_uptime_milestone_postprocess(accurate.to_string(), &summary, &task.task.goal);
        assert_eq!(out, accurate);
    }

    #[test]
    fn handles_cisco_uptime_without_boot_time_and_read_fact_payload() {
        let mut task = TaskSnapshot::new("uptimeが400日になるのはいつ？");
        let inner = serde_json::json!({
            "metadata": {"collected_at": "2026-12-31T09:00:00+09:00", "source_device": "CoreSW"},
            "system": [{"name": "CoreSW", "uptime": "1 year, 2 days, 12 hours, 0 minutes"}]
        })
        .to_string();
        task.evidence.push(crate::Evidence::from_tool(
            serde_json::json!({
                "fact": {"subject_id": "CoreSW"},
                "snapshots": [{"payload_json": inner}]
            })
            .to_string(),
            None,
            Some("read_fact".into()),
        ));
        let summary =
            extract_uptime_milestone_summary(&task.task.goal, "", &task.evidence).unwrap();
        assert_eq!(summary.observed_uptime_secs, 367 * 86_400 + 12 * 3_600);
        assert_eq!(summary.remaining_secs, 32 * 86_400 + 12 * 3_600);
        assert_eq!(
            summary
                .target_datetime
                .format("%Y-%m-%d %H:%M:%S %:z")
                .to_string(),
            "2027-02-01 21:00:00 +09:00"
        );
    }

    #[test]
    fn ignores_non_milestone_uptime_and_past_day_queries() {
        let mut task = TaskSnapshot::new("NakaokuGW のuptimeを教えて");
        task.evidence.push(crate::Evidence::from_tool(
            r#"{"system":[{"boot_time":"2025/05/08 15:01:16 +09:00","uptime":"602日 03:29:38"}]}"#,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        assert!(extract_uptime_milestone_summary(&task.task.goal, "", &task.evidence).is_none());
        assert!(
            extract_uptime_milestone_summary("過去7日間のuptime推移は？", "", &task.evidence)
                .is_none()
        );
    }

    #[test]
    fn computes_relative_date_hint_accurately() {
        let now = DateTime::parse_from_rfc3339("2026-12-31T18:42:36+09:00").unwrap();
        let hint = extract_relative_date_hint_at("今日の日付と、98日後の日付を教えて", now)
            .expect("relative date hint");
        assert!(hint.contains("2027-04-08"), "{hint}");
        assert!(hint.contains("2027年4月8日"), "{hint}");
        assert!(hint.contains("木曜日"), "{hint}");
    }
}
