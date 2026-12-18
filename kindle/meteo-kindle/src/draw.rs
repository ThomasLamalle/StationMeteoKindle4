//! A tiny 8-bit grey canvas with anti-aliased shapes and text, written to PNG for `eips`.

use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont, VariableFont};

pub const W: u32 = 600;
pub const H: u32 = 800;

/// Adwaita Sans (Inter), a variable font: one file, every weight.
static ADWAITA: &[u8] = include_bytes!("../assets/AdwaitaSans.ttf");

/// The weights the pages use: medium, semibold, bold, extra-bold, black.
pub struct Fonts {
    pub m: FontRef<'static>,
    pub sb: FontRef<'static>,
    pub b: FontRef<'static>,
    pub xb: FontRef<'static>,
    pub k: FontRef<'static>,
}

fn weight(w: f32) -> FontRef<'static> {
    let mut f = FontRef::try_from_slice(ADWAITA).expect("font");
    f.set_variation(b"wght", w);
    f
}

impl Fonts {
    pub fn load() -> Fonts {
        Fonts {
            m: weight(500.0),
            sb: weight(600.0),
            b: weight(700.0),
            xb: weight(800.0),
            k: weight(900.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// One of the 16 grey levels the Kindle shows (0, 17, …, 255).
pub fn quantize(v: u8) -> u8 {
    ((u16::from(v) + 8) / 17 * 17) as u8
}

fn seg_dist(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (x0 + t * dx - px, y0 + t * dy - py);
    (cx * cx + cy * cy).sqrt()
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![255; (w * h) as usize],
        }
    }

    #[cfg(test)]
    pub fn get(&self, x: u32, y: u32) -> u8 {
        self.px[(y * self.w + x) as usize]
    }

    /// Moves pixel (x, y) towards grey `v` by `cov` (0..1).
    fn blend(&mut self, x: i32, y: i32, v: u8, cov: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || cov <= 0.0 {
            return;
        }
        let i = (y as u32 * self.w + x as u32) as usize;
        let old = f32::from(self.px[i]);
        self.px[i] = (old + (f32::from(v) - old) * cov.min(1.0)).round() as u8;
    }

    /// Calls `cov(x_centre, y_centre)` over a box and blends the result.
    fn shade(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, v: u8, cov: impl Fn(f32, f32) -> f32) {
        let (xa, ya) = ((x0.floor() as i32).max(0), (y0.floor() as i32).max(0));
        let (xb, yb) = (
            (x1.ceil() as i32).min(self.w as i32 - 1),
            (y1.ceil() as i32).min(self.h as i32 - 1),
        );
        for y in ya..=yb {
            for x in xa..=xb {
                let c = cov(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                self.blend(x, y, v, c);
            }
        }
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, v: u8) {
        self.shade(x, y, x + w, y + h, v, |px, py| {
            let cx = (px + 0.5 - x).min(x + w - (px - 0.5)).min(1.0);
            let cy = (py + 0.5 - y).min(y + h - (py - 0.5)).min(1.0);
            cx.min(cy)
        });
    }

    /// A rounded bar with fully round ends.
    pub fn pill(&mut self, x: f32, y: f32, w: f32, h: f32, v: u8) {
        let r = h / 2.0;
        self.fill_rect(x + r, y, (w - h).max(0.0), h, v);
        self.fill_circle(x + r, y + r, r - 0.5, v);
        self.fill_circle(x + w - r, y + r, r - 0.5, v);
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, v: u8) {
        self.shade(
            cx - r - 1.0,
            cy - r - 1.0,
            cx + r + 1.0,
            cy + r + 1.0,
            v,
            |px, py| r + 0.5 - ((px - cx).powi(2) + (py - cy).powi(2)).sqrt(),
        );
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, v: u8) {
        self.shade(
            cx - r - 1.0,
            cy - r - 1.0,
            cx + r + 1.0,
            cy + r + 1.0,
            v,
            |px, py| {
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                (r + 0.5 - d).min(d - (r - t) + 0.5)
            },
        );
    }

    /// A line `t` px thick with round ends.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, v: u8) {
        let r = t / 2.0;
        self.shade(
            x0.min(x1) - r - 1.0,
            y0.min(y1) - r - 1.0,
            x0.max(x1) + r + 1.0,
            y0.max(y1) + r + 1.0,
            v,
            |px, py| r + 0.5 - seg_dist(px, py, x0, y0, x1, y1),
        );
    }

    /// Filled polygon (even-odd rule, no anti-aliasing).
    pub fn fill_poly(&mut self, pts: &[(f32, f32)], v: u8) {
        if pts.len() < 3 {
            return;
        }
        let ymin = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).max(0.0) as i32;
        let ymax = (pts.iter().map(|p| p.1).fold(f32::MIN, f32::max) as i32).min(self.h as i32 - 1);
        for y in ymin..=ymax {
            let yc = y as f32 + 0.5;
            let mut xs: Vec<f32> = Vec::new();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= yc) != (b.1 <= yc) {
                    xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(f32::total_cmp);
            for pair in xs.chunks(2) {
                if let [xa, xb] = pair {
                    for x in (xa - 0.5).ceil() as i32..=(xb - 0.5).floor() as i32 {
                        self.blend(x, y, v, 1.0);
                    }
                }
            }
        }
    }

    pub fn text_width(font: &FontRef, size: f32, s: &str) -> f32 {
        let sf = font.as_scaled(PxScale::from(size));
        let mut w = 0.0;
        let mut prev = None;
        for c in s.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                w += sf.kern(p, id);
            }
            w += sf.h_advance(id);
            prev = Some(id);
        }
        w
    }

    /// Draws `s` with its baseline at `base`; `x` is the left, centre or right edge. Returns the width.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        font: &FontRef,
        size: f32,
        x: f32,
        base: f32,
        s: &str,
        v: u8,
        align: Align,
    ) -> f32 {
        let w = Self::text_width(font, size, s);
        let mut caret = match align {
            Align::Left => x,
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
        };
        let sf = font.as_scaled(PxScale::from(size));
        let mut prev = None;
        for c in s.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                caret += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(size, point(caret, base));
            caret += sf.h_advance(id);
            prev = Some(id);
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| {
                    self.blend(
                        b.min.x as i32 + gx as i32,
                        b.min.y as i32 + gy as i32,
                        v,
                        cov,
                    )
                });
            }
        }
        w
    }

    /// PNG for `eips -g`: 8-bit grey, 16 levels, white below `usable_height`.
    pub fn to_png(&self, usable_height: u32) -> Vec<u8> {
        let cut = (usable_height.min(self.h) * self.w) as usize;
        let data: Vec<u8> = self
            .px
            .iter()
            .enumerate()
            .map(|(i, &p)| if i >= cut { 255 } else { quantize(p) })
            .collect();
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.w, self.h);
            enc.set_color(png::ColorType::Grayscale);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().expect("png header");
            wr.write_image_data(&data).expect("png data");
        }
        out
    }
}

#[cfg(test)]
pub fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(bytes);
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    (info.width, info.height, buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_levels() {
        let levels: std::collections::BTreeSet<u8> = (0..=255u8).map(quantize).collect();
        assert_eq!(levels.len(), 16);
        assert!(levels.iter().all(|v| v % 17 == 0));
        assert_eq!(
            (quantize(0), quantize(255), quantize(8), quantize(9)),
            (0, 255, 0, 17)
        );
    }

    #[test]
    fn png_is_quantized_and_blank_below_usable_height() {
        let mut c = Canvas::new(W, H);
        c.fill_rect(0.0, 0.0, 600.0, 800.0, 100);
        c.line(0.0, 0.0, 599.0, 799.0, 5.0, 0);
        let (w, h, px) = decode_png(&c.to_png(500));
        assert_eq!((w, h), (W, H));
        assert!(px.iter().all(|v| v % 17 == 0));
        assert!(px[..500 * 600].contains(&102));
        assert!(px[500 * 600..].iter().all(|&v| v == 255));
    }

    #[test]
    fn shapes_and_text_draw_inside_bounds() {
        let mut c = Canvas::new(100, 60);
        c.fill_circle(10.0, 10.0, 30.0, 0); // partly outside: no panic
        c.fill_poly(&[(50.0, 0.0), (99.0, 59.0), (60.0, 80.0)], 0);
        let f = Fonts::load();
        let w = c.text(&f.xb, 40.0, 50.0, 50.0, "12°", 0, Align::Center);
        assert!(w > 40.0 && w < 100.0, "{w}");
        assert_eq!(c.get(10, 10), 0);
    }
}
