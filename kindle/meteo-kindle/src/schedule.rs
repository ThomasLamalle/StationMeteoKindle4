//! When to wake up next, and why we woke up.

const DAY: u64 = 86_400;

fn in_quiet(sec_of_day: u64, quiet_start: u32, quiet_end: u32) -> bool {
    let (s, e) = (u64::from(quiet_start) * 3600, u64::from(quiet_end) * 3600);
    if s == e {
        false
    } else if s < e {
        (s..e).contains(&sec_of_day)
    } else {
        sec_of_day >= s || sec_of_day < e
    }
}

/// Seconds to sleep from local `hour:min`: one interval, unless that lands in quiet hours,
/// then until quiet hours end.
pub fn sleep_seconds(
    hour: u32,
    min: u32,
    interval_s: u64,
    quiet_start: u32,
    quiet_end: u32,
) -> u64 {
    let now = u64::from(hour) * 3600 + u64::from(min) * 60;
    if !in_quiet((now + interval_s) % DAY, quiet_start, quiet_end) {
        return interval_s;
    }
    let until_end = (u64::from(quiet_end) * 3600 + DAY - now) % DAY;
    if until_end == 0 {
        DAY
    } else {
        until_end
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Wake {
    /// The RTC alarm (or first start): refresh the forecast.
    Timer,
    /// Power button: show cached pages, no Wi-Fi.
    Button,
}

/// A wake within a minute of the alarm counts as the alarm.
pub fn wake_reason(now: i64, next_alarm: Option<i64>) -> Wake {
    match next_alarm {
        Some(a) if now < a - 60 => Wake::Button,
        _ => Wake::Timer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_durations() {
        assert_eq!(sleep_seconds(10, 15, 3600, 23, 6), 3600);
        assert_eq!(sleep_seconds(22, 30, 3600, 23, 6), 27000);
        assert_eq!(sleep_seconds(22, 0, 3600, 23, 6), 28800);
        assert_eq!(sleep_seconds(2, 0, 3600, 23, 6), 14400);
        assert_eq!(sleep_seconds(5, 30, 3600, 23, 6), 3600);
        assert_eq!(sleep_seconds(10, 0, 120, 23, 6), 120);
        assert_eq!(sleep_seconds(3, 0, 3600, 0, 0), 3600); // no quiet hours
        assert_eq!(sleep_seconds(13, 30, 3600, 14, 15), 5400); // quiet window inside the day
    }

    #[test]
    fn wake_reasons() {
        assert_eq!(wake_reason(1000, None), Wake::Timer);
        assert_eq!(wake_reason(1000, Some(1030)), Wake::Timer);
        assert_eq!(wake_reason(1000, Some(5000)), Wake::Button);
        assert_eq!(wake_reason(6000, Some(5000)), Wake::Timer);
    }
}
