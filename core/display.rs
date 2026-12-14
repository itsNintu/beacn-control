//! 800 × 480 Mix display. Each knob owns one independent 200-pixel column.
use ab_glyph::{Font, FontVec, ScaleFont, point};
use anyhow::{Context, Result};
use jpeg_encoder::{ColorType, Encoder};
use serde::Serialize;
use std::{fs, process::Command};

pub const WIDTH: usize = 200;
const HEIGHT: usize = 480;
const PAPER: u32 = 0x0c0d0e;
const INK: u32 = 0xf1f0eb;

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

pub struct Display {
    font: FontVec,
    icons: Vec<String>,
}

fn rgb(color: u32) -> [u8; 3] {
    [(color >> 16) as u8, (color >> 8) as u8, color as u8]
}
struct Canvas {
    data: Vec<u8>,
}
impl Canvas {
    fn new() -> Self {
        Self {
            data: rgb(PAPER).repeat(WIDTH * HEIGHT),
        }
    }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        for row in self
            .data
            .as_chunks_mut::<{ WIDTH * 3 }>()
            .0
            .iter_mut()
            .skip(y)
            .take(h)
        {
            for pixel in row.as_chunks_mut::<3>().0.iter_mut().skip(x).take(w) {
                pixel.copy_from_slice(&rgb(color));
            }
        }
    }
    fn text(&mut self, font: &FontVec, text: &str, baseline: usize, size: f32, color: u32) {
        // Scale a face lazily. Pre-rasterizing a full Nerd Font would keep
        // thousands of unused glyphs resident for the entire login session.
        let scale = font.height_unscaled() / font.units_per_em().unwrap_or(1000.);
        let width = |s: &str, px: f32| {
            let face = font.as_scaled(px * scale);
            s.chars()
                .map(|c| face.h_advance(face.glyph_id(c)))
                .sum::<f32>()
        };
        let mut phrase = text.to_string();
        let px = size.min(size * 182. / width(text, size).max(1.)).max(16.);
        if width(text, px) > 182. {
            while width(&phrase, px) > 164. {
                phrase.pop();
            }
            phrase.push('…');
        }
        let face = font.as_scaled(px * scale);
        let mut origin = (WIDTH as f32 - width(&phrase, px)) * 0.5;
        for c in phrase.chars() {
            let id = face.glyph_id(c);
            let glyph =
                id.with_scale_and_position(face.scale(), point(origin.round(), baseline as f32));
            origin += face.h_advance(id);
            let Some(shape) = font.outline_glyph(glyph) else {
                continue;
            };
            let top = shape.px_bounds().min;
            shape.draw(|x, y, a| {
                let u = top.x as i32 + x as i32;
                let v = top.y as i32 + y as i32;
                if !(0..WIDTH as i32).contains(&u) || !(0..HEIGHT as i32).contains(&v) {
                    return;
                }
                let p = (u as usize + WIDTH * v as usize) * 3;
                for (dest, ch) in self.data[p..p + 3].iter_mut().zip(rgb(color)) {
                    *dest = (*dest as f32 * (1. - a) + ch as f32 * a) as u8;
                }
            });
        }
    }
    fn icon(&mut self, index: usize, color: u32) {
        let icons = include_bytes!("icons.bin");
        for i in 0..576 {
            if icons[72 * index + i / 8] & (1 << (i % 8)) != 0 {
                self.rect(76 + (i % 24) * 2, 20 + (i / 24) * 2, 2, 2, color);
            }
        }
    }
    fn jpeg(&self) -> Result<Vec<u8>> {
        let mut jpeg = Vec::with_capacity(9000);
        Encoder::new(&mut jpeg, 87).encode(
            &self.data,
            WIDTH as u16,
            HEIGHT as u16,
            ColorType::Rgb,
        )?;
        Ok(jpeg)
    }
}

impl Display {
    pub fn new() -> Result<Self> {
        let file = Command::new("fc-match")
            .args(["-f", "%{file}", "monospace:bold"])
            .output()
            .context("Install fontconfig")?;
        let font = FontVec::try_from_vec(fs::read(String::from_utf8(file.stdout)?)?)
            .context("Cannot load the system monospace font")?;
        let icons = serde_json::from_str(include_str!("icons.json"))?;
        Ok(Self { font, icons })
    }
    fn paint(&self, s: &Strip) -> Canvas {
        let mut c = Canvas::new();
        c.rect(WIDTH - 1, 22, 1, 431, 0x242528);
        let color = if !s.live {
            0x888990
        } else if s.muted {
            0xfa807a
        } else {
            s.color
        };
        let icon = if !s.live {
            "plug"
        } else if s.muted {
            if s.icon == "mic" {
                "mic-off"
            } else {
                "volume-x"
            }
        } else {
            &s.icon
        };
        c.icon(
            self.icons.iter().position(|v| v == icon).unwrap_or(0),
            color,
        );
        c.text(
            &self.font,
            &s.title,
            103,
            27.,
            if s.live { INK } else { color },
        );
        for i in 0..20 {
            let y = 365 - i * 12;
            c.rect(38, y, 124, 8, 0x27292b);
            let fill = (s.level as usize).saturating_sub(i * 5).min(5);
            if s.live && !s.muted && fill > 0 {
                let height = (fill * 8).div_ceil(5);
                c.rect(38, y + 8 - height, 124, height, color);
            }
        }
        let (value, font, color_value) = if !s.live {
            ("IDLE".into(), 30., color)
        } else if s.muted {
            ("MUTED".into(), 32., color)
        } else {
            (format!("{}%", s.level), 51., INK)
        };
        c.text(&self.font, &value, 441, font, color_value);
        c.rect(38, 466, 124, 5, color);
        c
    }
    pub fn column(&self, strip: &Strip) -> Result<Vec<u8>> {
        self.paint(strip).jpeg()
    }
    pub fn preview(&self, frame: &Frame) -> Result<Vec<u8>> {
        let columns = frame.each_ref().map(|s| self.paint(s));
        let mut pixels = Vec::with_capacity(WIDTH * 4 * HEIGHT * 3);
        for row in 0..HEIGHT {
            for col in &columns {
                pixels.extend_from_slice(&col.data[3 * WIDTH * row..3 * WIDTH * (row + 1)]);
            }
        }
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, 92).encode(
            &pixels,
            (WIDTH * 4) as u16,
            HEIGHT as u16,
            ColorType::Rgb,
        )?;
        Ok(jpeg)
    }
}
