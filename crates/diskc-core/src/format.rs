//! Number and date formatting used in both the UI and the text reports.

use crate::localtime::LocalTime;

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// 1536 -> "1.5 KB". Uses 1024-based units, like Windows Explorer.
pub fn bytes(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    let text = format!("{value:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    format!("{text} {}", UNITS[unit])
}

/// 12480 -> "12,480".
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Local time -> "今天 14:05", "昨天 09:12" or "2026-11-03".
pub fn when(local: LocalTime) -> String {
    let today = LocalTime::now();
    let days = today.days_since(local);
    if days == 0 {
        format!("今天 {:02}:{:02}", local.hour, local.minute)
    } else if days == 1 {
        format!("昨天 {:02}:{:02}", local.hour, local.minute)
    } else {
        format!("{:04}-{:02}-{:02}", local.year, local.month, local.day)
    }
}

/// "2026-12-27 13:24:30"
pub fn datetime(local: LocalTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        local.year, local.month, local.day, local.hour, local.minute, local.second
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_uses_binary_units() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(1024 * 1024), "1 MB");
        assert_eq!(bytes(3 * 1024 * 1024 * 1024 + 512 * 1024 * 1024), "3.5 GB");
    }

    #[test]
    fn count_groups_thousands() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(12480), "12,480");
        assert_eq!(count(1234567), "1,234,567");
    }

    #[test]
    fn when_shows_today_yesterday_or_date() {
        let now = LocalTime::now();
        assert!(when(now).starts_with("今天 "));
        let past = LocalTime { year: 2020, month: 11, day: 3, hour: 9, minute: 5, second: 0 };
        assert_eq!(when(past), "2020-11-03");
    }
}
