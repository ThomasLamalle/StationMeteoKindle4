//! Bold weather icons drawn from shapes (readable from across the room).

use crate::draw::Canvas;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Sun,
    Moon,
    PartSun,
    PartMoon,
    Cloud,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
    Unknown,
}

/// WMO weather code → icon.
pub fn kind(code: Option<u8>, is_day: bool) -> Kind {
    match code {
        Some(0) => {
            if is_day {
                Kind::Sun
            } else {
                Kind::Moon
            }
        }
        Some(1 | 2) => {
            if is_day {
                Kind::PartSun
            } else {
                Kind::PartMoon
            }
        }
        Some(3) => Kind::Cloud,
        Some(45 | 48) => Kind::Fog,
        Some(51..=57) => Kind::Drizzle,
        Some(61..=67 | 80..=82) => Kind::Rain,
        Some(71..=77 | 85 | 86) => Kind::Snow,
        Some(95..=99) => Kind::Storm,
        _ => Kind::Unknown,
    }
}

fn sun(c: &mut Canvas, cx: f32, cy: f32, r: f32, v: u8) {
    c.fill_circle(cx, cy, r * 0.5, v);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let (s, co) = a.sin_cos();
        c.line(
            cx + co * r * 0.7,
            cy + s * r * 0.7,
            cx + co * r * 0.97,
            cy + s * r * 0.97,
            r * 0.13,
            v,
        );
    }
}

fn moon(c: &mut Canvas, cx: f32, cy: f32, r: f32, v: u8, paper: u8) {
    c.fill_circle(cx, cy, r, v);
    c.fill_circle(cx + r * 0.45, cy - r * 0.3, r * 0.82, paper);
}

fn cloud_shape(c: &mut Canvas, cx: f32, cy: f32, w: f32, grow: f32, v: u8) {
    c.fill_circle(cx - 0.22 * w, cy + 0.02 * w, 0.20 * w + grow, v);
    c.fill_circle(cx + 0.04 * w, cy - 0.10 * w, 0.27 * w + grow, v);
    c.fill_circle(cx + 0.27 * w, cy + 0.05 * w, 0.17 * w + grow, v);
    c.fill_rect(cx - 0.22 * w, cy + 0.02 * w, 0.49 * w, 0.20 * w + grow, v);
}

/// A cloud `w` wide, with a halo of the background colour so it stands out from what is behind it.
fn cloud(c: &mut Canvas, cx: f32, cy: f32, w: f32, v: u8, paper: u8) {
    cloud_shape(c, cx, cy, w, w * 0.06, paper);
    cloud_shape(c, cx, cy, w, 0.0, v);
}

/// The power symbol (circle open at the top, bar through the gap), radius `r`, stroke `t`.
pub fn power(c: &mut Canvas, cx: f32, cy: f32, r: f32, t: f32, ink: u8, paper: u8) {
    c.ring(cx, cy, r, t, ink);
    c.fill_rect(cx - r * 0.45, cy - r - 2.0, r * 0.9, r * 0.75, paper);
    c.line(cx, cy - r - t * 0.2, cx, cy - r * 0.15, t, ink);
}

/// Draws the icon for `code` centred on (cx, cy) in a box of `s` px, in `ink` on `paper`.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    c: &mut Canvas,
    code: Option<u8>,
    is_day: bool,
    cx: f32,
    cy: f32,
    s: f32,
    ink: u8,
    paper: u8,
) {
    let k = kind(code, is_day);
    let mid = ((u16::from(ink) + u16::from(paper)) / 2) as u8;
    let t = (s * 0.07).max(2.0);
    match k {
        Kind::Sun => sun(c, cx, cy, s * 0.5, ink),
        Kind::Moon => moon(c, cx, cy, s * 0.38, ink, paper),
        Kind::PartSun | Kind::PartMoon => {
            if k == Kind::PartSun {
                sun(c, cx - s * 0.16, cy - s * 0.18, s * 0.33, mid);
            } else {
                moon(c, cx - s * 0.16, cy - s * 0.2, s * 0.24, mid, paper);
            }
            cloud(c, cx + s * 0.06, cy + s * 0.1, s * 0.8, ink, paper);
        }
        Kind::Cloud => cloud(c, cx, cy + s * 0.02, s * 0.98, ink, paper),
        Kind::Fog => {
            for (i, w) in [0.8, 0.95, 0.7, 0.85].iter().enumerate() {
                let y = cy - s * 0.3 + i as f32 * s * 0.2;
                c.line(cx - s * w / 2.0, y, cx + s * w / 2.0, y, t * 1.2, ink);
            }
        }
        Kind::Drizzle | Kind::Rain | Kind::Snow | Kind::Storm => {
            cloud(c, cx, cy - s * 0.17, s * 0.88, ink, paper);
            for i in [-1.0f32, 0.0, 1.0] {
                let x = cx + i * s * 0.26;
                match k {
                    Kind::Rain => c.line(
                        x + s * 0.06,
                        cy + s * 0.14,
                        x - s * 0.04,
                        cy + s * 0.44,
                        t,
                        ink,
                    ),
                    Kind::Drizzle => {
                        c.fill_circle(x + s * 0.03, cy + s * 0.2, t * 0.8, ink);
                        c.fill_circle(x - s * 0.03, cy + s * 0.38, t * 0.8, ink);
                    }
                    Kind::Snow => {
                        let (y, r) = (cy + s * 0.3, s * 0.09);
                        for a in [0.0f32, 1.047, 2.094] {
                            let (sn, co) = a.sin_cos();
                            c.line(x - co * r, y - sn * r, x + co * r, y + sn * r, t * 0.7, ink);
                        }
                    }
                    _ => {}
                }
            }
            if k == Kind::Storm {
                let p: Vec<(f32, f32)> = [
                    (0.06, 0.08),
                    (-0.12, 0.31),
                    (0.0, 0.31),
                    (-0.08, 0.5),
                    (0.16, 0.22),
                    (0.04, 0.22),
                    (0.14, 0.08),
                ]
                .iter()
                .map(|(x, y)| (cx + x * s, cy + y * s))
                .collect();
                c.fill_poly(&p, ink);
            }
        }
        Kind::Unknown => c.ring(cx, cy, s * 0.3, t, mid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmo_codes() {
        assert_eq!(kind(Some(0), true), Kind::Sun);
        assert_eq!(kind(Some(0), false), Kind::Moon);
        assert_eq!(kind(Some(2), true), Kind::PartSun);
        assert_eq!(kind(Some(3), false), Kind::Cloud);
        assert_eq!(kind(Some(48), true), Kind::Fog);
        assert_eq!(kind(Some(53), true), Kind::Drizzle);
        assert_eq!(kind(Some(81), true), Kind::Rain);
        assert_eq!(kind(Some(75), true), Kind::Snow);
        assert_eq!(kind(Some(95), true), Kind::Storm);
        assert_eq!(kind(None, true), Kind::Unknown);
        assert_eq!(kind(Some(200), true), Kind::Unknown);
    }

    #[test]
    fn inverted_icons_draw_white() {
        for code in [0, 2, 3, 61] {
            let mut c = Canvas::new(120, 120);
            c.fill_rect(0.0, 0.0, 120.0, 120.0, 0);
            draw(&mut c, Some(code), false, 60.0, 60.0, 100.0, 255, 0);
            assert!(
                c.px.iter().filter(|&&v| v > 128).count() > 1500,
                "code {code}"
            );
        }
    }

    #[test]
    fn every_icon_draws_ink() {
        for code in [0, 1, 3, 45, 51, 61, 71, 95, 200] {
            for day in [true, false] {
                let mut c = Canvas::new(120, 120);
                draw(&mut c, Some(code), day, 60.0, 60.0, 100.0, 0, 255);
                assert!(c.px.iter().any(|&v| v < 128), "code {code}");
            }
        }
    }
}
