//! Monochrome 800 × 480 Mix screen. Draw in screen coordinates, clipping
//! each render to one 200-pixel USB column, including full-width Focus.
use ab_glyph::{Font, FontVec, ScaleFont, point};
use anyhow::{Context, Result};
use jpeg_encoder::{ColorType, Encoder};
use serde::Serialize;
use std::{
    f32::consts::{PI, TAU},
    fs,
    process::Command,
};

pub const WIDTH: usize = 200;
const HEIGHT: usize = 480;
const ICON: usize = 18;
const INK: u8 = 242;
const DIM: u8 = 131;
const RAIL: u8 = 48;
const FILL: u8 = 222;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Faders,
    Dials,
    BigType,
    Focus(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Strip {
    pub title: String,
    pub icon: String,
    pub color: u32,
    pub level: u8,
    pub muted: bool,
    pub live: bool,
}
pub type Frame = [Strip; 4];

impl Strip {
    fn ink(&self) -> u8 {
        if self.live { INK } else { DIM }
    }
    fn status(&self) -> Option<&'static str> {
        if !self.live {
            Some("IDLE")
        } else if self.muted {
            Some("MUTED")
        } else {
            None
        }
    }
    fn icon_name(&self) -> &str {
        match (self.live && self.muted, self.icon.as_str()) {
            (true, "mic") => "mic-off",
            (true, _) => "volume-x",
            (false, name) => name,
        }
    }
    fn position(&self, span: i32) -> i32 {
        (span * i32::from(self.level.min(100)) + 50) / 100
    }
}

pub struct Display {
    font: FontVec,
    icons: Vec<(String, [u8; ICON * ICON])>,
}

// Map the bundled 24px Pixelarticons masks to 18px once at startup.
// 4×4 samples per output pixel cover an exact 3:4 reduction.
fn icon_mask(index: usize) -> [u8; ICON * ICON] {
    let bits = include_bytes!("icons.bin");
    std::array::from_fn(|i| {
        let mut coverage = 0u16;
        for dy in 0..4 {
            for dx in 0..4 {
                let x = (i % ICON * 4 + dx) / 3;
                let y = (i / ICON * 4 + dy) / 3;
                let bit = index * 576 + y * 24 + x;
                coverage += u16::from((bits[bit / 8] >> (bit % 8)) & 1);
            }
        }
        ((coverage * 255 + 8) / 16) as u8
    })
}

impl Display {
    pub fn new() -> Result<Self> {
        let file = Command::new("fc-match")
            .args(["-f", "%{file}", "monospace:bold"])
            .output()
            .context("Install fontconfig")?;
        let font = FontVec::try_from_vec(fs::read(String::from_utf8(file.stdout)?)?)
            .context("Cannot load the system monospace font")?;
        let names: Vec<String> = serde_json::from_str(include_str!("icons.json"))?;
        let icons = names
            .into_iter()
            .enumerate()
            .map(|(i, name)| (name, icon_mask(i)))
            .collect();
        Ok(Self { font, icons })
    }

    fn paint(&self, frame: &Frame, view: View, i: usize) -> Vec<u8> {
        let mut c = Canvas {
            display: self,
            origin: (i * WIDTH) as i32,
            data: vec![0; WIDTH * HEIGHT],
        };
        let s = &frame[i];
        let x = c.origin + WIDTH as i32 / 2;
        if let View::Focus(active) = view {
            c.focus(&frame[active], s, x, i == active);
            return c.data;
        }
        if i > 0 {
            c.rect(c.origin, 32, 1, 416, 31);
        }
        c.icon(x, if view == View::Dials { 254 } else { 36 }, s);
        c.caption(x, &s.title, s.ink(), 176.);
        match view {
            View::Faders => c.fader(x, s),
            View::Dials => c.dial(x, s),
            View::BigType => c.horizontal(x - 72, 395, 144, 6, s),
            View::Focus(_) => unreachable!(),
        }
        if view == View::BigType {
            c.value(x, 248, s, 56, 28);
        } else {
            c.value(x, 444, s, 22, 16);
        }
        c.data
    }

    pub fn column(&self, frame: &Frame, view: View, i: usize) -> Result<Vec<u8>> {
        jpeg(&self.paint(frame, view, i), WIDTH)
    }

    pub fn preview(&self, frame: &Frame, view: View) -> Result<Vec<u8>> {
        let mut pixels = vec![0; WIDTH * 4 * HEIGHT];
        for i in 0..4 {
            let column = self.paint(frame, view, i);
            for (line, strip) in pixels
                .as_chunks_mut::<{ WIDTH * 4 }>()
                .0
                .iter_mut()
                .zip(column.as_chunks::<WIDTH>().0)
            {
                line[i * WIDTH..(i + 1) * WIDTH].copy_from_slice(strip);
            }
        }
        jpeg(&pixels, WIDTH * 4)
    }
}

// Keep the three-component JPEG format used by the Mix firmware.
fn jpeg(gray: &[u8], width: usize) -> Result<Vec<u8>> {
    let rgb: Vec<u8> = gray.iter().flat_map(|&v| [v; 3]).collect();
    let mut jpeg = Vec::with_capacity(9000);
    Encoder::new(&mut jpeg, 92).encode(&rgb, width as u16, HEIGHT as u16, ColorType::Rgb)?;
    Ok(jpeg)
}

struct Canvas<'a> {
    display: &'a Display,
    origin: i32,
    data: Vec<u8>,
}

impl<'a> Canvas<'a> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: u8) {
        let left = (x - self.origin).max(0);
        let right = (x - self.origin + w).min(WIDTH as i32);
        if left >= right {
            return;
        }
        for row in y.max(0)..(y + h).min(HEIGHT as i32) {
            let start = row as usize * WIDTH;
            self.data[start + left as usize..start + right as usize].fill(ink);
        }
    }

    fn pixel(&mut self, x: i32, y: i32, ink: u8) {
        let col = x - self.origin;
        if (0..WIDTH as i32).contains(&col) && (0..HEIGHT as i32).contains(&y) {
            self.data[y as usize * WIDTH + col as usize] = ink;
        }
    }

    fn icon(&mut self, x: i32, y: i32, s: &Strip) {
        let mask = self
            .display
            .icons
            .iter()
            .find(|(key, _)| key == s.icon_name())
            .unwrap_or(&self.display.icons[0]);
        let ink = if s.live { INK } else { 116 };
        for (i, &alpha) in mask.1.iter().enumerate() {
            let gray = (u16::from(ink) * u16::from(alpha) / 255) as u8;
            self.pixel(x - 9 + (i % ICON) as i32, y - 9 + (i / ICON) as i32, gray);
        }
    }

    fn face(&self, px: f32) -> ab_glyph::PxScaleFont<&'a FontVec> {
        let font = &self.display.font;
        font.as_scaled(px * font.height_unscaled() / font.units_per_em().unwrap_or(1000.))
    }

    fn measure(&self, text: &str, px: f32, spacing: f32) -> f32 {
        let face = self.face(px);
        text.chars()
            .map(|c| face.h_advance(face.glyph_id(c)) + spacing)
            .sum::<f32>()
            - spacing
    }

    fn text(&mut self, x: i32, baseline: i32, text: &str, px: f32, ink: u8, spacing: f32) {
        let width = self.measure(text, px, spacing);
        let mut left = x as f32 - width * 0.5;
        if left > (self.origin + WIDTH as i32) as f32 || left + width < self.origin as f32 {
            return;
        }
        // Rasterize only the characters in use, even with a large Nerd Font.
        let font = &self.display.font;
        let face = self.face(px);
        for ch in text.chars() {
            let id = face.glyph_id(ch);
            let glyph =
                id.with_scale_and_position(face.scale(), point(left.round(), baseline as f32));
            left += face.h_advance(id) + spacing;
            let Some(shape) = font.outline_glyph(glyph) else {
                continue;
            };
            let p = shape.px_bounds().min;
            shape.draw(|dx, dy, a| {
                self.pixel(
                    p.x as i32 + dx as i32,
                    p.y as i32 + dy as i32,
                    (ink as f32 * a) as u8,
                );
            });
        }
    }

    fn caption(&mut self, x: i32, title: &str, ink: u8, max_width: f32) {
        let mut label: String = title
            .chars()
            .filter(|ch| !ch.is_control())
            .take(80)
            .flat_map(char::to_uppercase)
            .collect();
        let mut size = 17.;
        while size > 14. && self.measure(&label, size, 1.) > max_width {
            size -= 1.;
        }
        if self.measure(&label, size, 1.) > max_width {
            let limit = max_width - self.measure("…", size, 1.) - 1.;
            while self.measure(&label, size, 1.) > limit && label.pop().is_some() {}
            label.push('…');
        }
        self.text(x, 78, &label, size, ink, 1.);
    }

    fn value(&mut self, x: i32, center: i32, s: &Strip, size: i32, percent: i32) {
        if let Some(status) = s.status() {
            let px = (size / 2).max(17) as f32;
            self.text(
                x,
                center + (px * 0.36).round() as i32,
                status,
                px,
                s.ink(),
                1.,
            );
            return;
        }
        let digits = s.level.to_string();
        let num_width = self.measure(&digits, size as f32, 0.);
        let sign_width = self.measure("%", percent as f32, 0.);
        let gap = (size as f32 * 0.09).round();
        let y = center + (size as f32 * 0.36).round() as i32;
        self.text(
            x - ((sign_width + gap) / 2.).round() as i32,
            y,
            &digits,
            size as f32,
            INK,
            0.,
        );
        self.text(
            x + ((num_width + gap) / 2.).round() as i32,
            y - 1,
            "%",
            percent as f32,
            INK,
            0.,
        );
    }

    fn fader(&mut self, x: i32, s: &Strip) {
        const TOP: i32 = 112;
        const BOTTOM: i32 = 402;
        const TRAVEL: i32 = BOTTOM - TOP;
        for n in 0..=10 {
            let major = n % 5 == 0;
            let (w, h, ink) = if major { (16, 2, 133) } else { (8, 1, 83) };
            let ink = if s.live { ink } else { 38 };
            let row = BOTTOM - n * TRAVEL / 10 - h / 2;
            self.rect(x - 34 - w, row, w, h, ink);
            self.rect(x + 34, row, w, h, ink);
        }
        self.rect(
            x - 4,
            TOP - 4,
            8,
            TRAVEL + 8,
            if s.live { RAIL } else { 29 },
        );
        if s.status().is_some() {
            return;
        }
        let y = BOTTOM - s.position(TRAVEL);
        self.rect(x - 4, y, 8, BOTTOM + 4 - y, FILL);
        self.rect(x - 6, y - 11, 12, 22, 0);
        self.rect(x - 28, y - 7, 56, 14, INK);
        self.rect(x - 27, y - 8, 54, 16, INK);
        self.rect(x - 25, y - 1, 50, 2, 36);
    }

    fn horizontal(&mut self, x: i32, y: i32, width: i32, height: i32, s: &Strip) {
        self.rect(x, y, width, height, if s.live { RAIL } else { 29 });
        if s.status().is_none() {
            let fill = s.position(width);
            self.rect(x, y, fill, height, FILL);
            self.rect(x + fill - 2, y - 5, 4, height + 10, INK);
        }
    }

    fn dial(&mut self, x: i32, s: &Strip) {
        // A 270-degree sweep with flat ends and a radial position mark.
        const SWEEP: f32 = 1.5 * PI;
        let angle = SWEEP * f32::from(s.level) / 100.;
        let live = s.status().is_none();
        for dy in -82..=82 {
            for dx in -82..=82 {
                let distance = ((dx * dx + dy * dy) as f32).sqrt();
                let edge = (distance - 73.).abs();
                if edge > 9. {
                    continue;
                }
                let theta = ((dy as f32).atan2(dx as f32) - 0.75 * PI).rem_euclid(TAU);
                let mark = live && (theta - angle).abs().min(TAU - (theta - angle).abs()) < 0.035;
                let (gray, coverage) = if mark {
                    (INK, 8.5 - edge)
                } else if theta <= SWEEP {
                    let gray = if !s.live {
                        29
                    } else if live && theta < angle {
                        FILL
                    } else {
                        RAIL
                    };
                    (gray, 3.5 - edge)
                } else {
                    continue;
                };
                self.pixel(
                    x + dx,
                    254 + dy,
                    (gray as f32 * coverage.clamp(0., 1.)) as u8,
                );
            }
        }
    }

    fn focus(&mut self, active: &Strip, s: &Strip, x: i32, selected: bool) {
        self.icon(400, 36, active);
        self.caption(400, &active.title, active.ink(), 700.);
        self.value(400, 171, active, 100, 48);
        self.horizontal(48, 269, 704, 8, active);
        self.rect(48, 323, 704, 1, 31);
        self.icon(x, 365, s);
        self.value(x, 413, s, 22, 16);
        if selected {
            self.rect(x - 26, 451, 52, 3, s.ink());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;

    #[test]
    fn faders_keep_the_approved_geometry_and_ignore_panel_colors() {
        let display = Display::new().unwrap();
        let mut frame = Model::new(true).unwrap().frame();
        frame[0].level = 50;
        let col = display.paint(&frame, View::Faders, 0);
        let at = |x: usize, y: usize| col[y * WIDTH + x];
        for x in 96..104 {
            assert_eq!((at(x, 107), at(x, 108)), (0, RAIL));
            assert_eq!((at(x, 405), at(x, 406)), (FILL, 0));
        }
        assert_eq!((at(100, 250), at(100, 257), at(100, 264)), (INK, 36, INK));
        assert!(col[..58 * WIDTH].iter().any(|p| *p > 0));
        for y in 0..58 {
            for x in 0..WIDTH {
                if !(91..109).contains(&x) || !(27..45).contains(&y) {
                    assert_eq!(at(x, y), 0);
                }
            }
        }
        frame[0].title = "OuTPuT".into();
        frame[0].color = 0xff0000;
        assert!(col == display.paint(&frame, View::Faders, 0));
    }

    #[test]
    fn endpoints_muted_and_idle_are_distinct_on_every_layout() {
        let display = Display::new().unwrap();
        let mut frame = Model::new(true).unwrap().frame();
        for view in [View::Faders, View::Dials, View::BigType, View::Focus(0)] {
            let mut render = |level, muted, live| {
                frame[0].level = level;
                frame[0].muted = muted;
                frame[0].live = live;
                display.paint(&frame, view, 0)
            };
            let zero = render(0, false, true);
            let full = render(100, false, true);
            let muted = render(100, true, true);
            let idle = render(0, false, false);
            assert!(zero != full && zero != muted && zero != idle && muted != idle);
            assert!(muted == render(0, true, true));
            assert!(idle == render(100, false, false));
        }
    }

    #[test]
    fn focus_is_continuous_across_usb_boundaries() {
        let display = Display::new().unwrap();
        let mut frame = Model::new(true).unwrap().frame();
        frame[2].level = 50;
        frame[2].title = "Long label with Unicode 🙂".repeat(20);
        for i in 0..4 {
            let col = display.paint(&frame, View::Focus(2), i);
            let row = &col[270 * WIDTH..271 * WIDTH];
            let expected = [(0, FILL), (FILL, INK), (INK, RAIL), (RAIL, 0)];
            assert_eq!((row[0], row[WIDTH - 1]), expected[i]);
            assert_eq!(col[452 * WIDTH + 100], if i == 2 { INK } else { 0 });
        }
    }
}
