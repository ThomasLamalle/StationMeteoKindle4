//! The three pages, drawn on a 600×800 canvas, content in the top `usable_height` px.

use crate::draw::{Align, Canvas, Fonts, H, W};
use crate::forecast::Weather;
use crate::icons;
use crate::time::{hhmm, local, MONTHS, WEEKDAYS};

pub const PAGES: usize = 3;
const DASH: &str = "—";

pub struct Status {
    pub now: i64,
    pub battery: Option<u8>,
    /// The last refresh failed: `fetched_at` is old.
    pub offline: bool,
    pub place: String,
    /// A refresh is running (shown in the header).
    pub busy: bool,
    /// Drawn just before sleeping: buttons do nothing until Power is pressed, so say so.
    pub asleep: bool,
}

pub fn render(page: usize, w: &Weather, st: &Status, f: &Fonts) -> Canvas {
    let mut c = Canvas::new(W, H);
    let title = match page {
        0 => st.place.as_str(),
        1 => "Next 24 h",
        _ => "Next 5 days",
    };
    header(&mut c, f, title, page, w, st);
    match page {
        0 => now_page(&mut c, w, st, f),
        1 => hours_page(&mut c, w, st, f),
        _ => days_page(&mut c, w, st, f),
    }
    c
}

pub fn deg(t: Option<f32>) -> String {
    t.map_or(DASH.into(), |x| format!("{}°", x.round() as i32))
}

pub fn mm(x: Option<f32>) -> String {
    match x {
        None => DASH.into(),
        Some(x) if x < 0.05 => "0 mm".into(),
        Some(x) if x < 10.0 => format!("{x:.1} mm"),
        Some(x) => format!("{x:.0} mm"),
    }
}

pub fn compass(deg: f32) -> &'static str {
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
        [((deg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

fn header(c: &mut Canvas, f: &Fonts, title: &str, page: usize, w: &Weather, st: &Status) {
    let clock = format!(
        "{}   {}",
        hhmm(st.now, w.utc_offset),
        st.battery.map_or(format!("{DASH}%"), |b| format!("{b}%"))
    );
    let right = if st.busy {
        "updating…".to_string()
    } else if st.asleep {
        clock
    } else {
        format!("{}/{}   {clock}", page + 1, PAGES)
    };
    let (ink, paper) = if st.offline { (255, 0) } else { (0, 255) };
    if st.offline {
        c.fill_rect(0.0, 0.0, W as f32, 48.0, 0);
        let since = if w.fetched_at == 0 {
            "no data".to_string()
        } else if local(w.fetched_at, w.utc_offset).day == local(st.now, w.utc_offset).day {
            hhmm(w.fetched_at, w.utc_offset)
        } else {
            format!(
                "{} {}",
                WEEKDAYS[local(w.fetched_at, w.utc_offset).wday],
                hhmm(w.fetched_at, w.utc_offset)
            )
        };
        c.text(
            &f.bold,
            28.0,
            12.0,
            34.0,
            &format!("OFFLINE · {since}"),
            255,
            Align::Left,
        );
    } else {
        c.text(&f.bold, 32.0, 12.0, 35.0, title, 0, Align::Left);
        c.fill_rect(0.0, 46.0, W as f32, 3.0, 0);
    }
    let rw = c.text(&f.reg, 26.0, 588.0, 34.0, &right, ink, Align::Right);
    if st.asleep && !st.busy {
        let x = 588.0 - rw - 22.0;
        let tw = c.text(&f.reg, 22.0, x, 32.0, "to interact", ink, Align::Right);
        icons::power(c, x - tw - 20.0, 24.0, 12.0, 3.5, ink, paper);
    }
}

fn cell(c: &mut Canvas, f: &Fonts, x: f32, y: f32, label: &str, value: &str) {
    c.text(&f.reg, 24.0, x, y + 20.0, label, 85, Align::Left);
    c.text(&f.bold, 40.0, x, y + 60.0, value, 0, Align::Left);
}

fn now_page(c: &mut Canvas, w: &Weather, st: &Status, f: &Fonts) {
    let n = &w.now;
    icons::draw(c, n.code, n.is_day, 135.0, 165.0, 200.0);
    c.text(&f.bold, 230.0, 425.0, 228.0, &deg(n.temp), 0, Align::Center);
    c.text(
        &f.reg,
        34.0,
        425.0,
        272.0,
        &format!("feels like {}", deg(n.feels_like)),
        0,
        Align::Center,
    );
    c.fill_rect(12.0, 290.0, 576.0, 2.0, 170);

    let today = w.day_of(st.now).or(w.daily.first());
    let wind = match (n.wind_kmh, n.wind_dir) {
        (Some(s), Some(d)) => format!("{} km/h {}", s.round() as i32, compass(d)),
        (Some(s), None) => format!("{} km/h", s.round() as i32),
        _ => DASH.into(),
    };
    let sun = today.and_then(|d| {
        Some(format!(
            "{} – {}",
            hhmm(d.sunrise?, w.utc_offset),
            hhmm(d.sunset?, w.utc_offset)
        ))
    });
    let (x0, x1) = (16.0, 316.0);
    cell(
        c,
        f,
        x0,
        298.0,
        "Humidity",
        &n.humidity
            .map_or(DASH.into(), |h| format!("{}%", h.round() as i32)),
    );
    cell(c, f, x0, 364.0, "Wind", &wind);
    cell(c, f, x0, 430.0, "Rain next hour", &mm(n.rain_next_hour));
    cell(
        c,
        f,
        x1,
        298.0,
        "Today",
        &format!(
            "{} / {}",
            deg(today.and_then(|d| d.tmin)),
            deg(today.and_then(|d| d.tmax))
        ),
    );
    cell(
        c,
        f,
        x1,
        364.0,
        "Sunrise – sunset",
        &sun.unwrap_or(DASH.into()),
    );
    cell(
        c,
        f,
        x1,
        430.0,
        "Rain today",
        &mm(today.and_then(|d| d.precip_mm)),
    );
}

fn no_data(c: &mut Canvas, f: &Fonts, what: &str) {
    c.text(&f.bold, 40.0, 300.0, 270.0, what, 85, Align::Center);
}

fn hours_page(c: &mut Canvas, w: &Weather, st: &Status, f: &Fonts) {
    let start = st.now - st.now.rem_euclid(3600);
    let hrs: Vec<_> = w.hourly.iter().filter(|h| h.ts >= start).take(25).collect();
    let temps: Vec<f32> = hrs.iter().filter_map(|h| h.temp).collect();
    if hrs.len() < 2 || temps.is_empty() {
        return no_data(c, f, "No hourly forecast");
    }
    let (gx0, gx1, ty0, ty1) = (72.0f32, 578.0f32, 140.0f32, 322.0f32);
    let step = (gx1 - gx0) / (hrs.len() - 1) as f32;
    let x = |i: usize| gx0 + i as f32 * step;
    let (tmin, tmax) = temps
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &t| (a.min(t), b.max(t)));
    let (mut lo, mut hi) = ((tmin - 1.0).floor(), (tmax + 1.0).ceil());
    if hi - lo < 6.0 {
        let pad = ((6.0 - (hi - lo)) / 2.0).ceil();
        lo -= pad;
        hi += pad;
    }
    let ty = |t: f32| ty1 - (t - lo) / (hi - lo) * (ty1 - ty0);

    // Grid: horizontal every 1/2/5/10 degrees, vertical every 3 hours.
    let gs = [1.0f32, 2.0, 5.0, 10.0]
        .into_iter()
        .find(|g| (hi - lo) / g <= 5.0)
        .unwrap_or(20.0);
    let mut g = (lo / gs).ceil() * gs;
    while g <= hi {
        c.fill_rect(gx0, ty(g).round(), gx1 - gx0, 1.0, 190);
        c.text(
            &f.reg,
            22.0,
            gx0 - 8.0,
            ty(g) + 8.0,
            &format!("{}°", g as i32),
            60,
            Align::Right,
        );
        g += gs;
    }
    for (i, h) in hrs.iter().enumerate() {
        let l = local(h.ts, w.utc_offset);
        if !l.hour.is_multiple_of(3) {
            continue;
        }
        let midnight = l.hour == 0;
        c.fill_rect(
            x(i).round() - 1.0,
            ty0 - 6.0,
            if midnight { 3.0 } else { 1.0 },
            ty1 - ty0 + 12.0,
            if midnight { 60 } else { 200 },
        );
        let label = if midnight {
            WEEKDAYS[l.wday].to_string()
        } else {
            format!("{}h", l.hour)
        };
        c.text(
            if midnight { &f.bold } else { &f.reg },
            22.0,
            x(i),
            352.0,
            &label,
            0,
            Align::Center,
        );
        icons::draw(c, h.code, w.is_day_at(h.ts + 1800), x(i), 82.0, 48.0);
    }

    // Temperature curve, with the highest and lowest values written on it.
    for i in 1..hrs.len() {
        if let (Some(a), Some(b)) = (hrs[i - 1].temp, hrs[i].temp) {
            c.line(x(i - 1), ty(a), x(i), ty(b), 5.0, 0);
        }
    }
    let pos = |want: f32| hrs.iter().position(|h| h.temp == Some(want)).unwrap_or(0);
    let (imax, imin) = (pos(tmax), pos(tmin));
    let clampx = |v: f32| v.clamp(gx0 + 20.0, gx1 - 20.0);
    c.text(
        &f.bold,
        30.0,
        clampx(x(imax)),
        ty(tmax) - 12.0,
        &deg(Some(tmax)),
        0,
        Align::Center,
    );
    if imin != imax {
        c.text(
            &f.bold,
            30.0,
            clampx(x(imin)),
            ty(tmin) + 36.0,
            &deg(Some(tmin)),
            0,
            Align::Center,
        );
    }

    // Rain bars.
    let (ry0, ry1) = (396.0f32, 466.0f32);
    let rain: Vec<f32> = hrs.iter().map(|h| h.precip_mm.unwrap_or(0.0)).collect();
    let total: f32 = rain[1..].iter().sum();
    let peak = rain.iter().cloned().fold(0.0f32, f32::max);
    c.text(&f.reg, 22.0, 12.0, 388.0, "Rain", 60, Align::Left);
    if peak < 0.05 {
        c.text(
            &f.reg,
            30.0,
            325.0,
            432.0,
            "No rain expected",
            85,
            Align::Center,
        );
    } else {
        let scale = peak.max(2.0);
        for (i, mmv) in rain.iter().enumerate().skip(1) {
            let hgt = mmv / scale * (ry1 - ry0);
            if hgt > 0.5 {
                c.fill_rect(x(i - 1) + step * 0.12, ry1 - hgt, step * 0.76, hgt, 70);
            }
        }
        c.text(
            &f.reg,
            22.0,
            gx1,
            388.0,
            &format!("max {}/h", mm(Some(peak))),
            60,
            Align::Right,
        );
    }
    c.fill_rect(gx0, ry1, gx1 - gx0, 2.0, 0);
    c.text(
        &f.bold,
        26.0,
        12.0,
        496.0,
        &format!("Next 24 h: {}", mm(Some(total))),
        0,
        Align::Left,
    );
}

fn days_page(c: &mut Canvas, w: &Weather, st: &Status, f: &Fonts) {
    let days: Vec<_> = w.daily.iter().filter(|d| d.date > st.now).take(5).collect();
    if days.is_empty() {
        return no_data(c, f, "No daily forecast");
    }
    for (i, d) in days.iter().enumerate() {
        let y0 = 52.0 + i as f32 * 89.0;
        let l = local(d.date, w.utc_offset);
        c.text(
            &f.bold,
            36.0,
            14.0,
            y0 + 44.0,
            WEEKDAYS[l.wday],
            0,
            Align::Left,
        );
        c.text(
            &f.reg,
            24.0,
            14.0,
            y0 + 76.0,
            &format!("{} {}", l.day, MONTHS[(l.month - 1) as usize]),
            70,
            Align::Left,
        );
        icons::draw(c, d.code, true, 175.0, y0 + 44.0, 74.0);
        c.text(
            &f.bold,
            50.0,
            330.0,
            y0 + 62.0,
            &deg(d.tmax),
            0,
            Align::Right,
        );
        c.text(
            &f.reg,
            40.0,
            425.0,
            y0 + 62.0,
            &deg(d.tmin),
            85,
            Align::Right,
        );
        c.text(
            &f.reg,
            30.0,
            588.0,
            y0 + 58.0,
            &mm(d.precip_mm),
            0,
            Align::Right,
        );
        if i + 1 < days.len() {
            c.fill_rect(12.0, y0 + 88.0, 576.0, 1.0, 170);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::decode_png;
    use crate::forecast::{parse, FIXTURE, FIXTURE_NOW};

    fn status(offline: bool) -> Status {
        Status {
            now: FIXTURE_NOW,
            battery: Some(96),
            offline,
            place: "Locmiquélic".into(),
            busy: offline,
            asleep: !offline,
        }
    }

    fn ink_rows(c: &Canvas) -> (u32, u32) {
        let rows: Vec<u32> = (0..c.h)
            .filter(|&y| (0..c.w).any(|x| c.get(x, y) < 200))
            .collect();
        (rows[0], *rows.last().unwrap())
    }

    #[test]
    fn every_page_renders_inside_usable_height() {
        let f = Fonts::load();
        let w = parse(FIXTURE, FIXTURE_NOW).unwrap();
        for weather in [w, Weather::default()] {
            for offline in [false, true] {
                for p in 0..PAGES {
                    let c = render(p, &weather, &status(offline), &f);
                    let (_, last) = ink_rows(&c);
                    assert!(last < 500, "page {p} draws down to y={last}");
                    let (_, _, px) = decode_png(&c.to_png(500));
                    assert!(px[500 * 600..].iter().all(|&v| v == 255));
                }
            }
        }
    }

    #[test]
    fn formatting() {
        assert_eq!(deg(Some(-0.4)), "0°");
        assert_eq!(deg(Some(11.6)), "12°");
        assert_eq!(deg(None), "—");
        assert_eq!(
            (mm(Some(0.01)), mm(Some(2.345)), mm(Some(12.7))),
            ("0 mm".into(), "2.3 mm".into(), "13 mm".into())
        );
        assert_eq!(
            (compass(0.0), compass(210.0), compass(350.0), compass(-90.0)),
            ("N", "SW", "N", "W")
        );
    }
}
