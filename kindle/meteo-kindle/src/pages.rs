//! The three pages (design "B2 meteogram"), drawn on a 600×800 canvas, content in the top `usable_height` px.
//! Mock-ups: docs/design/page-options-b.html.

use crate::draw::{Align, Canvas, Fonts, H, W};
use crate::forecast::{Hour, Weather};
use crate::icons;
use crate::time::{hhmm, local, WEEKDAYS};

pub const PAGES: usize = 3;
const DASH: &str = "—";
const GREY: u8 = 68;
const LIGHT: u8 = 187;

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
        Some(x) => format!("{} mm", mm_short(x)),
    }
}

fn mm_short(x: f32) -> String {
    if x < 0.05 {
        "0".into()
    } else if x < 10.0 {
        format!("{x:.1}")
    } else {
        format!("{x:.0}")
    }
}

/// WMO weather code in a few words.
pub fn describe(code: Option<u8>) -> &'static str {
    match code {
        Some(0) => "Clear",
        Some(1) => "Mostly clear",
        Some(2) => "Partly cloudy",
        Some(3) => "Overcast",
        Some(45 | 48) => "Fog",
        Some(51..=55) => "Drizzle",
        Some(56 | 57) => "Freezing drizzle",
        Some(61..=65) => "Rain",
        Some(66 | 67) => "Freezing rain",
        Some(71..=77) => "Snow",
        Some(80..=82) => "Showers",
        Some(85 | 86) => "Snow showers",
        Some(95..=99) => "Thunderstorm",
        _ => "",
    }
}

fn int(x: f32) -> String {
    format!("{}", x.round() as i32)
}

// ---- Shared pieces ----

/// Top right, right-aligned at x = 580: [power hint] [time, or offline pill] [battery] [page].
/// The battery is left out when it does not fit after `left`.
fn status_line(c: &mut Canvas, f: &Fonts, w: &Weather, st: &Status, page: usize, left: f32) {
    let (size, base, gap) = (20.0, 38.0, 16.0);
    let first = if st.busy {
        ("updating…".to_string(), false)
    } else if st.offline {
        let since = if w.fetched_at == 0 {
            "no data yet".to_string()
        } else if local(w.fetched_at, w.utc_offset).day == local(st.now, w.utc_offset).day {
            format!("offline since {}", hhmm(w.fetched_at, w.utc_offset))
        } else {
            format!(
                "offline since {}",
                WEEKDAYS[local(w.fetched_at, w.utc_offset).wday]
            )
        };
        (since, true)
    } else {
        (hhmm(st.now, w.utc_offset), false)
    };
    let hint_w = Canvas::text_width(&f.m, size, "to interact") + 30.0;
    let first_w = Canvas::text_width(&f.b, size, &first.0) + if first.1 { 24.0 } else { 0.0 };
    let page_txt = (!st.asleep).then(|| format!("{}/{}", page + 1, PAGES));
    let batt = st.battery.map(|b| format!("{b}%"));
    let width = |t: &Option<String>| {
        t.as_ref()
            .map_or(0.0, |t| Canvas::text_width(&f.m, size, t) + gap)
    };
    let mut total = first_w + width(&page_txt) + if st.asleep { hint_w + gap } else { 0.0 };
    let batt = if 580.0 - total - width(&batt) >= left {
        batt
    } else {
        None
    };
    total += width(&batt);
    let _ = total;

    let mut x = 580.0;
    for t in [page_txt, batt].into_iter().flatten() {
        x -= c.text(&f.m, size, x, base, &t, 0, Align::Right) + gap;
    }
    if first.1 {
        c.pill(x - first_w, base - 22.0, first_w, 30.0, 0);
        c.pill(x - first_w + 3.0, base - 19.0, first_w - 6.0, 24.0, 255);
        c.text(
            &f.b,
            size,
            x - first_w / 2.0,
            base,
            &first.0,
            0,
            Align::Center,
        );
    } else {
        c.text(&f.b, size, x, base, &first.0, 0, Align::Right);
    }
    x -= first_w + gap;
    if st.asleep {
        let tw = c.text(&f.m, size, x, base, "to interact", 0, Align::Right);
        icons::power(c, x - tw - 16.0, base - 7.0, 10.0, 3.0, 0, 255);
    }
}

fn header(c: &mut Canvas, f: &Fonts, title: &str, page: usize, w: &Weather, st: &Status) {
    let tw = c.text(&f.xb, 26.0, 20.0, 38.0, title, 0, Align::Left);
    status_line(c, f, w, st, page, 20.0 + tw + 20.0);
}

/// An arrow pointing where the wind blows to (it comes `from` degrees).
fn arrow(c: &mut Canvas, cx: f32, cy: f32, len: f32, from: f32, v: u8, t: f32) {
    let a = (from + 180.0).to_radians();
    let (dx, dy) = (a.sin(), -a.cos());
    let tip = (cx + dx * len / 2.0, cy + dy * len / 2.0);
    let base = (tip.0 - dx * len * 0.42, tip.1 - dy * len * 0.42);
    c.line(
        cx - dx * len / 2.0,
        cy - dy * len / 2.0,
        base.0 + dx * 2.0,
        base.1 + dy * 2.0,
        t,
        v,
    );
    let (px, py, hw) = (-dy, dx, len * 0.27);
    c.fill_poly(
        &[
            tip,
            (base.0 + px * hw, base.1 + py * hw),
            (base.0 - px * hw, base.1 - py * hw),
        ],
        v,
    );
}

/// Wind symbol: a plain ring with N E S W around it, crossed by an arrow pointing where the
/// wind blows to (it comes `from` degrees).
fn wind_rose(c: &mut Canvas, f: &Fonts, cx: f32, cy: f32, r: f32, from: Option<f32>) {
    c.ring(cx, cy, r, 2.0, LIGHT);
    let lr = r + 11.0;
    c.text(&f.b, 16.0, cx, cy - lr + 6.0, "N", 0, Align::Center);
    c.text(&f.sb, 14.0, cx, cy + lr + 5.0, "S", GREY, Align::Center);
    c.text(&f.sb, 14.0, cx + lr, cy + 5.0, "E", GREY, Align::Center);
    c.text(&f.sb, 14.0, cx - lr, cy + 5.0, "W", GREY, Align::Center);
    match from {
        Some(d) => {
            let a = (d + 180.0).to_radians();
            let (dx, dy) = (a.sin(), -a.cos());
            let (px, py) = (-dy, dx);
            let tip = (cx + dx * (r - 2.0), cy + dy * (r - 2.0));
            let base = (tip.0 - dx * 22.0, tip.1 - dy * 22.0);
            c.line(
                cx - dx * (r - 6.0),
                cy - dy * (r - 6.0),
                base.0,
                base.1,
                6.0,
                0,
            );
            c.fill_poly(
                &[
                    tip,
                    (base.0 + px * 13.0, base.1 + py * 13.0),
                    (base.0 - px * 13.0, base.1 - py * 13.0),
                ],
                0,
            );
        }
        None => c.fill_circle(cx, cy, 3.0, 0),
    }
}

/// Up (max) or down (min) triangle, `s` px wide, its base on `y` (up) or its top on `y` (down).
fn tri(c: &mut Canvas, x: f32, y: f32, s: f32, up: bool, v: u8) {
    let h = s * 0.8;
    let pts = if up {
        [(x, y), (x + s, y), (x + s / 2.0, y - h)]
    } else {
        [(x, y - h), (x + s, y - h), (x + s / 2.0, y)]
    };
    c.fill_poly(&pts, v);
}

/// Sea temperature: a thermometer standing in a wave, in a box `w` px wide from (x, y).
fn sea_icon(c: &mut Canvas, x: f32, y: f32, w: f32, v: u8) {
    let tx = x + w / 2.0;
    c.ring(tx, y + 24.0, 6.0, 2.5, v);
    c.fill_circle(tx, y + 24.0, 3.0, v);
    c.line(tx - 3.5, y + 2.0, tx - 3.5, y + 19.0, 2.5, v);
    c.line(tx + 3.5, y + 2.0, tx + 3.5, y + 19.0, 2.5, v);
    c.ring(tx, y + 2.0, 3.5, 2.5, v);
    c.fill_rect(tx - 2.0, y + 2.0, 4.0, 4.0, 255);
    c.line(tx, y + 10.0, tx, y + 20.0, 2.5, v);
    let steps = 24;
    let mut prev = None;
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let (px, py) = (
            x + u * w,
            y + 36.0 - 3.0 * (u * 2.0 * std::f32::consts::TAU).sin(),
        );
        if let Some((qx, qy)) = prev {
            c.line(qx, qy, px, py, 2.5, v);
        }
        prev = Some((px, py));
    }
}

/// A temperature label: black pill (or outlined) centred on (cx, cy).
/// Skipped when it would overlap one in `placed`.
fn bubble(
    c: &mut Canvas,
    f: &Fonts,
    placed: &mut Vec<(f32, f32, f32)>,
    cx: f32,
    cy: f32,
    txt: &str,
    filled: bool,
) {
    let w = Canvas::text_width(&f.xb, 22.0, txt) + 22.0;
    let x = (cx - w / 2.0).clamp(2.0, 598.0 - w);
    if placed
        .iter()
        .any(|&(px, py, pw)| x < px + pw + 4.0 && px < x + w + 4.0 && (cy - py).abs() < 36.0)
    {
        return;
    }
    placed.push((x, cy, w));
    c.pill(x, cy - 16.0, w, 32.0, 0);
    if !filled {
        c.pill(x + 3.0, cy - 13.0, w - 6.0, 26.0, 255);
    }
    c.text(
        &f.xb,
        22.0,
        x + w / 2.0,
        cy + 8.0,
        txt,
        if filled { 255 } else { 0 },
        Align::Center,
    );
}

/// Grey for a rain rate in mm per hour: darker = heavier.
fn rain_grey(per_hour: f32) -> u8 {
    match per_hour {
        x if x < 1.0 => 187,
        x if x < 2.0 => 153,
        x if x < 4.0 => 119,
        _ => 68,
    }
}

/// Rain bars from x0 to x1 standing on `base`, dotted scale lines at `grid` mm, values on the peaks.
#[allow(clippy::too_many_arguments)]
fn rain_bars(
    c: &mut Canvas,
    f: &Fonts,
    x0: f32,
    x1: f32,
    base: f32,
    height: f32,
    vals: &[f32],
    max: f32,
    grid: &[f32],
    hours_per_bar: f32,
    unit: &str,
) {
    let bw = (x1 - x0) / vals.len().max(1) as f32;
    for &g in grid {
        let y = (base - g / max * height).round();
        let mut x = x0;
        while x < x1 {
            c.fill_rect(x, y, 3.0, 2.0, LIGHT);
            x += 8.0;
        }
        c.text(
            &f.sb,
            18.0,
            x1 + 4.0,
            y + 6.0,
            &format!("{} mm", g),
            GREY,
            Align::Left,
        );
    }
    c.text(&f.sb, 18.0, x1 + 4.0, base + 18.0, unit, GREY, Align::Left);
    for (i, &v) in vals.iter().enumerate() {
        let h = v.min(max) / max * height;
        if h > 1.0 {
            c.fill_rect(
                x0 + i as f32 * bw + bw * 0.12,
                base - h,
                bw * 0.76,
                h,
                rain_grey(v / hours_per_bar),
            );
        }
        let prev = if i > 0 { vals[i - 1] } else { 0.0 };
        let next = vals.get(i + 1).copied().unwrap_or(0.0);
        if v >= hours_per_bar.min(3.0) && v >= prev && v > next {
            c.text(
                &f.xb,
                20.0,
                x0 + i as f32 * bw + bw / 2.0,
                base - h - 6.0,
                &mm_short(v),
                0,
                Align::Center,
            );
        }
    }
    c.fill_rect(x0, base, x1 - x0, 3.0, 0);
}

fn no_data(c: &mut Canvas, f: &Fonts, what: &str) {
    c.text(&f.xb, 34.0, 300.0, 270.0, what, GREY, Align::Center);
}

// ---- Page 1: now ----

fn now_page(c: &mut Canvas, w: &Weather, st: &Status, f: &Fonts) {
    let n = &w.now;
    let today = w.day_of(st.now).or(w.daily.first());
    // Black on white only: some pixels of this screen stay white and show through black areas.
    c.fill_rect(282.0, 16.0, 3.0, 468.0, 0);
    c.text(&f.b, 22.0, 22.0, 40.0, &st.place, 0, Align::Left);
    icons::draw(c, n.code, n.is_day, 140.0, 130.0, 110.0, 0, 255);
    let t = deg(n.temp);
    let size = (130.0 * 250.0 / Canvas::text_width(&f.k, 130.0, &t)).min(130.0);
    c.text(&f.k, size, 140.0, 318.0, &t, 0, Align::Center);
    c.text(
        &f.sb,
        28.0,
        140.0,
        366.0,
        describe(n.code),
        0,
        Align::Center,
    );
    c.text(
        &f.m,
        22.0,
        140.0,
        398.0,
        &format!("feels like {}", deg(n.feels_like)),
        GREY,
        Align::Center,
    );

    // Today's min and max, under the current temperature
    c.fill_rect(40.0, 424.0, 200.0, 1.0, LIGHT);
    let (lo, hi) = (
        deg(today.and_then(|d| d.tmin)),
        deg(today.and_then(|d| d.tmax)),
    );
    // Each value centred in its half, a triangle before it: down for the min, up for the max.
    for (cx, s, up) in [(80.0, &lo, false), (200.0, &hi, true)] {
        let gw = 16.0 + 8.0 + Canvas::text_width(&f.xb, 36.0, s);
        let x0 = cx - gw / 2.0;
        tri(c, x0, 462.0, 16.0, up, 0);
        c.text(&f.xb, 36.0, x0 + 24.0, 468.0, s, 0, Align::Left);
    }
    status_line(c, f, w, st, 0, 300.0);

    let x = 304.0;
    // Wind: direction symbol, then the speed with the gusts below it, in grey
    wind_rose(c, f, x + 50.0, 112.0, 36.0, n.wind_dir);
    let sx = x + 116.0;
    match n.wind_kmh {
        Some(s) => {
            let sw = c.text(&f.xb, 48.0, sx, 112.0, &int(s), 0, Align::Left);
            c.text(&f.sb, 18.0, sx + sw + 6.0, 112.0, "km/h", 0, Align::Left);
        }
        None => drop(c.text(&f.xb, 48.0, sx, 112.0, DASH, 0, Align::Left)),
    }
    if let Some(g) = n.gusts {
        let gw = c.text(&f.xb, 30.0, sx, 152.0, &int(g), GREY, Align::Left);
        c.text(&f.sb, 18.0, sx + gw + 6.0, 152.0, "km/h", GREY, Align::Left);
    }

    // Sea temperature
    c.fill_rect(x, 192.0, 282.0, 1.0, LIGHT);
    sea_icon(c, x + 4.0, 200.0, 36.0, 0);
    let sw = c.text(
        &f.xb,
        34.0,
        x + 56.0,
        236.0,
        &deg(n.sea_temp),
        0,
        Align::Left,
    );
    c.text(&f.m, 20.0, x + 66.0 + sw, 236.0, "sea", GREY, Align::Left);
    c.fill_rect(x, 254.0, 282.0, 1.0, LIGHT);

    // Rain, next 12 hours
    c.text(&f.b, 20.0, x, 282.0, "Rain, next 12 hours", 0, Align::Left);
    let start = st.now - st.now.rem_euclid(3600);
    let next: Vec<&Hour> = w.hourly.iter().filter(|h| h.ts > start).take(12).collect();
    if next.is_empty() {
        c.text(&f.xb, 28.0, x, 350.0, DASH, GREY, Align::Left);
    } else {
        let vals: Vec<f32> = next.iter().map(|h| h.precip_mm.unwrap_or(0.0)).collect();
        let (x1, base) = (530.0, 384.0);
        rain_bars(
            c,
            f,
            x,
            x1,
            base,
            78.0,
            &vals,
            3.0,
            &[1.0, 2.0, 3.0],
            1.0,
            "per h",
        );
        let bw = (x1 - x) / vals.len() as f32;
        for (i, h) in next.iter().enumerate() {
            if i % 3 == 0 {
                // A bar covers the hour before its time stamp: label its start.
                let l = local(h.ts - 3600, w.utc_offset);
                c.text(
                    &f.sb,
                    18.0,
                    x + i as f32 * bw,
                    408.0,
                    &format!("{}h", l.hour),
                    0,
                    Align::Left,
                );
            }
        }
    }

    // Bottom facts
    c.text(
        &f.xb,
        30.0,
        x,
        452.0,
        &mm(today.and_then(|d| d.precip_mm)),
        0,
        Align::Left,
    );
    c.text(&f.m, 18.0, x, 476.0, "rain today", GREY, Align::Left);
    c.text(
        &f.xb,
        30.0,
        x + 150.0,
        452.0,
        &n.humidity.map_or(DASH.into(), |h| format!("{}%", int(h))),
        0,
        Align::Left,
    );
    c.text(&f.m, 18.0, x + 150.0, 476.0, "humidity", GREY, Align::Left);
}

// ---- Pages 2 and 3: meteograms ----

/// How a meteogram groups the hours: page 2 shows every hour, page 3 zooms out to 5 days.
struct Zoom {
    /// Temperature curve: one point every N hours.
    temp_step: usize,
    /// Rain: one bar per N hours.
    rain_step: usize,
    rain_max: f32,
    rain_grid: &'static [f32],
    rain_unit: &'static str,
    /// Wind: one arrow per N hours.
    wind_step: usize,
    days: bool,
}

const X0: f32 = 40.0;
const X1: f32 = 530.0;

fn meteogram(c: &mut Canvas, w: &Weather, f: &Fonts, hrs: &[&Hour], z: &Zoom) {
    let n = hrs.len();
    let x = |i: f32| X0 + i * (X1 - X0) / (n - 1) as f32;
    let temps: Vec<f32> = hrs.iter().filter_map(|h| h.temp).collect();
    let (tmin, tmax) = temps
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &t| (a.min(t), b.max(t)));
    let (lo, hi) = ((tmin - 1.0).floor(), (tmax + 1.0).ceil());
    let y = |t: f32| 180.0 - (t - lo) / (hi - lo) * 84.0;
    let off = w.utc_offset;

    // Day boundaries and the time axis.
    for (i, h) in hrs.iter().enumerate() {
        let l = local(h.ts, off);
        if z.days && l.hour == 0 && i > 0 && i + 1 < n {
            c.fill_rect(x(i as f32) - 1.0, 52.0, 2.0, 296.0, LIGHT);
        }
        if !z.days && (i == 0 || (l.hour.is_multiple_of(3) && i > 1)) {
            let label = if i == 0 {
                "now".to_string()
            } else if l.hour == 0 {
                WEEKDAYS[l.wday].to_string()
            } else {
                format!("{}h", l.hour)
            };
            c.text(
                if l.hour == 0 { &f.k } else { &f.sb },
                20.0,
                x(i as f32),
                220.0,
                &label,
                0,
                Align::Center,
            );
        }
    }
    if z.days {
        for d in 0..(n - 1) / 24 {
            let mid = hrs[d * 24].ts + 12 * 3600;
            let l = local(mid, off);
            let cx = x(d as f32 * 24.0 + 12.0);
            c.text(
                &f.xb,
                22.0,
                cx,
                220.0,
                &format!("{} {}", WEEKDAYS[l.wday], l.day),
                0,
                Align::Center,
            );
            icons::draw(
                c,
                w.day_of(mid).and_then(|d| d.code),
                true,
                cx,
                64.0,
                34.0,
                0,
                255,
            );
        }
    } else {
        for i in (0..n.saturating_sub(3)).filter(|&i| local(hrs[i].ts, off).hour.is_multiple_of(3))
        {
            let h = hrs[i + 1];
            icons::draw(
                c,
                h.code,
                w.is_day_at(h.ts),
                x(i as f32 + 1.5),
                64.0,
                30.0,
                0,
                255,
            );
        }
    }

    // Temperature curve and its labels.
    let mut placed = Vec::new();
    let pts: Vec<(f32, f32)> = hrs
        .iter()
        .enumerate()
        .filter(|(i, _)| i % z.temp_step == 0 || *i == n - 1)
        .filter_map(|(i, h)| Some((x(i as f32), y(h.temp?))))
        .collect();
    for p in pts.windows(2) {
        c.line(p[0].0, p[0].1, p[1].0, p[1].1, 5.0, 0);
    }
    if z.days {
        for d in 0..(n - 1) / 24 {
            let day = &hrs[d * 24..(d * 24 + 24).min(n)];
            let pick = |want_max: bool| {
                day.iter()
                    .enumerate()
                    .filter_map(|(i, h)| Some((i, h.temp?)))
                    .reduce(|a, b| {
                        if (b.1 > a.1) == want_max && b.1 != a.1 {
                            b
                        } else {
                            a
                        }
                    })
            };
            if let (Some((imax, tmx)), Some((imin, tmn))) = (pick(true), pick(false)) {
                bubble(
                    c,
                    f,
                    &mut placed,
                    x((d * 24 + imin) as f32),
                    y(tmn),
                    &deg(Some(tmn)),
                    false,
                );
                bubble(
                    c,
                    f,
                    &mut placed,
                    x((d * 24 + imax) as f32),
                    y(tmx),
                    &deg(Some(tmx)),
                    true,
                );
            }
        }
    } else {
        for (i, h) in hrs.iter().enumerate() {
            if i % 6 == 3 {
                if let Some(t) = h.temp {
                    bubble(c, f, &mut placed, x(i as f32), y(t), &deg(Some(t)), true);
                }
            }
        }
    }

    // Rain: one bar per group of hours; a value covers the hour before its time stamp.
    let vals: Vec<f32> = hrs[1..]
        .chunks(z.rain_step)
        .map(|g| g.iter().map(|h| h.precip_mm.unwrap_or(0.0)).sum())
        .collect();
    rain_bars(
        c,
        f,
        X0,
        X1,
        340.0,
        100.0,
        &vals,
        z.rain_max,
        z.rain_grid,
        z.rain_step as f32,
        z.rain_unit,
    );

    // Wind: strongest speed and gust of each group, arrow of the strongest hour.
    let mut strongest_gust = 0.0f32;
    for (k, g) in hrs[1..].chunks(z.wind_step).enumerate() {
        let Some(top) = g
            .iter()
            .filter(|h| h.wind_kmh.is_some())
            .max_by(|a, b| a.wind_kmh.partial_cmp(&b.wind_kmh).unwrap())
        else {
            continue;
        };
        let cx = x(k as f32 * z.wind_step as f32 + g.len() as f32 / 2.0 + 0.5);
        if let Some(d) = top.wind_dir {
            arrow(c, cx, 376.0, 28.0, d, 0, 4.0);
        }
        c.text(
            &f.xb,
            22.0,
            cx,
            418.0,
            &int(top.wind_kmh.unwrap_or(0.0)),
            0,
            Align::Center,
        );
        if let Some(gust) = g.iter().filter_map(|h| h.gusts).reduce(f32::max) {
            strongest_gust = strongest_gust.max(gust);
            if gust >= 70.0 {
                let gw = Canvas::text_width(&f.xb, 18.0, &int(gust)) + 16.0;
                c.pill(cx - gw / 2.0, 425.0, gw, 22.0, 0);
                c.text(&f.xb, 18.0, cx, 442.0, &int(gust), 255, Align::Center);
            } else {
                c.text(&f.m, 18.0, cx, 442.0, &int(gust), GREY, Align::Center);
            }
        }
    }
    c.text(&f.sb, 18.0, X1 + 4.0, 418.0, "km/h", GREY, Align::Left);
    c.text(&f.sb, 18.0, X1 + 4.0, 442.0, "gusts", GREY, Align::Left);

    let total: f32 = vals.iter().sum();
    let span = if z.days {
        format!(" in {} days", (n - 1) / 24)
    } else {
        " in 24 h".to_string()
    };
    c.text(
        &f.xb,
        24.0,
        20.0,
        488.0,
        &format!("{} of rain{}", mm(Some(total)), span),
        0,
        Align::Left,
    );
    if strongest_gust > 0.0 {
        c.text(
            &f.xb,
            24.0,
            580.0,
            488.0,
            &format!("gusts up to {} km/h", int(strongest_gust)),
            0,
            Align::Right,
        );
    }
}

fn hours_page(c: &mut Canvas, w: &Weather, st: &Status, f: &Fonts) {
    header(c, f, "Next 24 hours", 1, w, st);
    let start = st.now - st.now.rem_euclid(3600);
    let hrs: Vec<&Hour> = w.hourly.iter().filter(|h| h.ts >= start).take(25).collect();
    if hrs.len() < 4 || hrs.iter().all(|h| h.temp.is_none()) {
        return no_data(c, f, "No hourly forecast");
    }
    let z = Zoom {
        temp_step: 1,
        rain_step: 1,
        rain_max: 3.0,
        rain_grid: &[1.0, 2.0, 3.0],
        rain_unit: "per h",
        wind_step: 3,
        days: false,
    };
    meteogram(c, w, f, &hrs, &z);
}

fn days_page(c: &mut Canvas, w: &Weather, st: &Status, f: &Fonts) {
    header(c, f, "Next 5 days", 2, w, st);
    let Some(first) = w.daily.iter().find(|d| d.date > st.now) else {
        return no_data(c, f, "No daily forecast");
    };
    let hrs: Vec<&Hour> = w
        .hourly
        .iter()
        .filter(|h| h.ts >= first.date && h.ts <= first.date + 5 * 86_400)
        .collect();
    if hrs.len() < 25 || hrs.iter().all(|h| h.temp.is_none()) {
        return no_data(c, f, "No daily forecast");
    }
    let z = Zoom {
        temp_step: 3,
        rain_step: 6,
        rain_max: 6.0,
        rain_grid: &[2.0, 4.0, 6.0],
        rain_unit: "per 6 h",
        wind_step: 12,
        days: true,
    };
    meteogram(c, w, f, &hrs, &z);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::decode_png;
    use crate::forecast::{parse, FIXTURE, FIXTURE_NOW};

    fn status(offline: bool, asleep: bool) -> Status {
        Status {
            now: FIXTURE_NOW,
            battery: Some(96),
            offline,
            place: "Locmiquélic".into(),
            busy: false,
            asleep,
        }
    }

    #[test]
    fn every_page_renders_inside_usable_height() {
        let f = Fonts::load();
        let w = parse(FIXTURE, FIXTURE_NOW).unwrap();
        for weather in [w, Weather::default()] {
            for (offline, asleep) in [(false, false), (true, false), (false, true), (true, true)] {
                for p in 0..PAGES {
                    let c = render(p, &weather, &status(offline, asleep), &f);
                    let last = (0..c.h)
                        .rev()
                        .find(|&y| (0..c.w).any(|x| c.get(x, y) < 200))
                        .unwrap();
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
        assert_eq!((describe(Some(61)), describe(None)), ("Rain", ""));
    }
}
