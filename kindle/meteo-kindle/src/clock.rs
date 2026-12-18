//! The Kindle's clock can reset to 2012; HTTPS needs a correct date.

use crate::time::days_from_civil;

/// Before 2025-01-01: the clock is certainly wrong.
pub fn needs_sync(now: i64) -> bool {
    now < 1_735_689_600
}

/// Parses an HTTP `Date` header ("Thu, 18 Dec 2026 17:00:00 GMT") to Unix seconds.
pub fn from_http_date(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.split_whitespace().collect();
    if p.len() < 5 {
        return None;
    }
    let day: i64 = p[1].parse().ok()?;
    let month = crate::time::MONTHS.iter().position(|m| *m == p[2])? as i64 + 1;
    let year: i64 = p[3].parse().ok()?;
    let hms: Vec<i64> = p[4]
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    if hms.len() != 3 || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day) * 86400 + hms[0] * 3600 + hms[1] * 60 + hms[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_date() {
        assert_eq!(
            from_http_date("Fri, 18 Dec 2026 17:00:00 GMT"),
            Some(1_797_613_200)
        );
        assert_eq!(from_http_date("garbage"), None);
        assert_eq!(from_http_date("Fri, 18 Foo 2026 17:00:00 GMT"), None);
        assert_eq!(from_http_date("Fri, 18 Dec 2026 17:00 GMT"), None);
    }

    #[test]
    fn sync_needed_only_for_old_dates() {
        assert!(needs_sync(1_340_000_000)); // 2012
        assert!(!needs_sync(1_797_613_200)); // 2026
    }
}
