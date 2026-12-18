//! One CSV line per wake: time, temperature, humidity, battery.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

pub fn append(
    path: &Path,
    ts: i64,
    utc_offset: i32,
    temp: Option<f32>,
    humidity: Option<f32>,
    battery: Option<u8>,
) -> std::io::Result<()> {
    let new = std::fs::metadata(path)
        .map(|m| m.len() == 0)
        .unwrap_or(true);
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    if new {
        writeln!(f, "time,temp_c,humidity_pct,battery_pct")?;
    }
    let l = crate::time::local(ts, utc_offset);
    writeln!(
        f,
        "{}-{:02}-{:02} {:02}:{:02},{},{},{}",
        l.year,
        l.month,
        l.day,
        l.hour,
        l.min,
        opt(temp),
        opt(humidity),
        opt(battery)
    )?;
    f.sync_all()
}

#[cfg(test)]
mod tests {
    #[test]
    fn header_once_and_empty_fields() {
        let dir = std::env::temp_dir().join(format!("meteo-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("log.csv");
        let _ = std::fs::remove_file(&p);
        super::append(&p, 1_797_613_200, 3600, Some(11.6), Some(75.0), Some(96)).unwrap();
        super::append(&p, 1_797_616_800, 3600, None, None, None).unwrap();
        let s = std::fs::read_to_string(&p).unwrap();
        assert_eq!(s, "time,temp_c,humidity_pct,battery_pct\n2026-12-18 18:00,11.6,75,96\n2026-12-18 19:00,,,\n");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
