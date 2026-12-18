//! Calendar maths without a time-zone database: Open-Meteo gives the UTC offset.

pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub min: u32,
    /// 0 = Monday
    pub wday: usize,
}

pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn local(ts: i64, utc_offset: i32) -> Local {
    let t = ts + i64::from(utc_offset);
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    Local {
        year,
        month,
        day,
        hour: (secs / 3600) as u32,
        min: (secs % 3600 / 60) as u32,
        wday: (days + 3).rem_euclid(7) as usize,
    }
}

pub fn hhmm(ts: i64, utc_offset: i32) -> String {
    let l = local(ts, utc_offset);
    format!("{:02}:{:02}", l.hour, l.min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_weekday() {
        // 2026-12-18 17:00 UTC is a Friday, 18:00 in Paris (UTC+1)
        let ts = days_from_civil(2026, 12, 18) * 86400 + 17 * 3600;
        let l = local(ts, 3600);
        assert_eq!(
            (l.year, l.month, l.day, l.hour, l.min),
            (2026, 12, 18, 18, 0)
        );
        assert_eq!(WEEKDAYS[l.wday], "Fri");
        assert_eq!(local(0, 0).wday, 3); // 1970-01-01 was a Thursday
        assert_eq!(hhmm(ts + 5 * 60, 3600), "18:05");
    }

    #[test]
    fn leap_day() {
        let l = local(days_from_civil(2028, 2, 29) * 86400, 0);
        assert_eq!((l.year, l.month, l.day), (2028, 2, 29));
    }
}
