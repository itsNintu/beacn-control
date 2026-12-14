//! Mic settings are read on attach. Only an explicit edit may write a single
//! whitelisted key. Never replay a cached profile over a newly attached mic.
use crate::usb::{Link, Model};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, f32>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    Integer,
    Real,
    Selection,
    Ring,
}

#[derive(Clone, Copy, Debug)]
struct Param {
    address: [u8; 3],
    format: Format,
    lo: f32,
    hi: f32,
    demo: f32,
}

impl Param {
    fn encode(&self, value: f32) -> Result<[u8; 4]> {
        ensure!(
            value.is_finite() && (self.lo..=self.hi).contains(&value),
            "Value must be between {} and {}",
            self.lo,
            self.hi
        );
        if self.format != Format::Real {
            ensure!(value.fract() == 0.0, "A whole number is required");
        }
        if self.format == Format::Ring {
            ensure!(
                matches!(value as u8, 0 | 1 | 2 | 5 | 6 | 7 | 10 | 11),
                "Unsupported lighting mode"
            );
        }
        Ok(match self.format {
            Format::Real | Format::Selection => value.to_le_bytes(),
            Format::Integer | Format::Ring => (value as i32).to_le_bytes(),
        })
    }
    fn response(&self, answer: &[u8]) -> Result<f32> {
        ensure!(
            answer.len() == 8 && answer[..3] == self.address && answer[3] == 0xa4,
            "Unexpected microphone reply"
        );
        let raw: [u8; 4] = answer[4..].try_into()?;
        let number = match self.format {
            Format::Real | Format::Selection => f32::from_le_bytes(raw),
            Format::Integer | Format::Ring => i32::from_le_bytes(raw) as f32,
        };
        // Some firmware reports older light patterns that cannot be set by
        // current firmware. Preserve the actual number until the user edits it.
        ensure!(number.is_finite(), "Invalid microphone value");
        Ok(number)
    }
    fn read(&self, link: &mut Link) -> Result<f32> {
        let [a, b, c] = self.address;
        self.response(&link.request(&[a, b, c, 0xa3])?)
    }
    fn packet(&self, value: f32) -> Result<[u8; 8]> {
        let [a, b, c] = self.address;
        let [w, x, y, z] = self.encode(value)?;
        Ok([a, b, c, 0xa4, w, x, y, z])
    }
    fn write(&self, link: &mut Link, value: f32) -> Result<f32> {
        link.send(&self.packet(value)?)?;
        let actual = self.read(link)?;
        ensure!(
            actual == value,
            "Microphone reported {actual} after requesting {value}"
        );
        Ok(actual)
    }
}

fn fields(version: u32) -> BTreeMap<String, Param> {
    use Format::*;
    let mut result = BTreeMap::new();
    let mut add = |name: &str, address: [u8; 3], format, lo: f32, hi: f32, demo: f32| {
        result.insert(
            name.to_string(),
            Param {
                address,
                format,
                lo,
                hi,
                demo,
            },
        );
    };
    let modern = version >= 0x13000000;
    for (name, group, field, kind, min, max, sample) in [
        ("gain", 10, 0, Integer, 3., 20., 11.),
        ("headphones", 0, 4, Real, -70., 0., -24.),
        ("monitor", 0, 6, Real, -100., 6., -10.),
        ("linked", 0, 7, Integer, 0., 1., 0.),
        ("outputGain", 0, 16, Real, 0., 12., 2.),
        ("headphoneType", 0, 17, Integer, 0., 3., 1.),
        ("hpEq", 0, 18, Integer, 0., 1., 1.),
        ("light", 1, 0, Ring, 0., 11., 0.),
        ("color", 1, 1, Integer, 0., 16777215., 0x85d8bd as f32),
        ("color2", 1, 2, Integer, 0., 16777215., 0x788bff as f32),
        ("speed", 1, 4, Integer, -10., 10., 4.),
        ("brightness", 1, 5, Integer, 0., 100., 55.),
        ("meterSource", 1, 6, Integer, 0., 1., 0.),
        ("meterSensitivity", 1, 7, Real, 0., 10., 4.),
        ("muteLight", 1, 8, Integer, 0., 2., 1.),
        ("muteColor", 1, 9, Integer, 0., 16777215., 0xff625c as f32),
        ("sleepLight", 1, 11, Integer, 0., 2., 1.),
        ("sleepBrightness", 1, 12, Integer, 0., 100., 10.),
        ("eq", 2, 0, Integer, 0., 1., 1.),
        ("compressor", 5, 0, Integer, 0., 1., 0.),
        ("deEssAmount", 6, 3, Real, 0., 100., 45.),
        ("deEss", 6, 4, Integer, 0., 1., 1.),
        ("exciteAmount", 7, 1, Real, 0., 100., 40.),
        ("exciteFrequency", 7, 2, Real, 600., 5000., 3500.),
        ("excite", 7, 3, Integer, 0., 1., 0.),
        ("expander", 8, 0, Integer, 0., 1., 1.),
        ("noise", 9, 0, Integer, 0., 1., 1.),
        ("noiseAmount", 9, 2, Real, 0., 100., 65.),
        ("noiseStyle", 9, 4, Integer, 0., 2., 1.),
        ("noiseSensitivity", 9, 5, Real, -120., -60., -75.),
        ("noiseAdapt", 9, 8, Real, 100., 5000., 1200.),
    ] {
        add(name, [group, field, 0], kind, min, max, sample);
    }
    let bass = if modern { 0 } else { 12 };
    add("bass", [4, bass, 0], Integer, 0., 1., 1.);
    add(
        "bassPreset",
        [4, bass + 1, 0],
        if modern { Integer } else { Selection },
        0.,
        3.,
        1.,
    );
    add("bassAmount", [4, bass + 2, 0], Real, 0., 10., 3.);
    if !modern {
        for (index, label) in ["low", "mid", "high"].iter().enumerate() {
            let band = index as u8 * 16;
            add(
                &format!("hp.{label}"),
                [3, band + 2, 0],
                Real,
                -12.,
                12.,
                0.,
            );
            add(
                &format!("hp.{label}.on"),
                [3, band + 5, 0],
                Integer,
                0.,
                1.,
                1.,
            );
        }
    }
    for bank in 0..=1 {
        for (prefix, group) in [("compressor", 5), ("expander", 8)] {
            let mut param = |suffix: &str, index: u8, kind, lo, hi, sample| {
                add(
                    &format!("{prefix}.{bank}.{suffix}"),
                    [group, index + 16 * bank, 0],
                    kind,
                    lo,
                    hi,
                    sample,
                );
            };
            param("attack", 1, Real, 1., 2000., 10.);
            param("release", 2, Real, 1., 2000., 200.);
            if group == 5 {
                param("threshold", 3, Real, -40., 0., -18.);
                param("makeup", 5, Real, 0., 12., 3.);
                param("ratio", 6, Real, 1., 16., 3.);
                param("on", 7, Integer, 0., 1., 1.);
            } else {
                param("threshold", 3, Real, -90., 0., -52.);
                param("ratio", 4, Real, 1., 10., 2.);
                param("on", 5, Integer, 0., 1., 1.);
            }
        }
        for band in 0..9 {
            let base = 16 * band + if version > 0x13000000 { 2 } else { 1 };
            let mut eq = |suffix: &str, offset: u8, kind, lo, hi, sample| {
                add(
                    &format!("eq.{bank}.{band}.{suffix}"),
                    [2, base + offset, bank],
                    kind,
                    lo,
                    hi,
                    sample,
                );
            };
            eq("type", 0, Integer, 0., 6., if band == 0 { 2. } else { 4. });
            eq(
                "gain",
                1,
                Real,
                -12.,
                12.,
                [0., 2.5, -1.5, 1., 3., 0., 0., 0., 0.][band as usize],
            );
            eq(
                "hz",
                2,
                Real,
                20.,
                20000.,
                [60., 130., 400., 1600., 5600., 8000., 10000., 14000., 16000.][band as usize],
            );
            eq("q", 3, Real, 0.1, 10., 0.7);
            eq("on", 4, Integer, 0., 1., if band < 5 { 1. } else { 0. });
        }
    }
    result
}

pub struct Mic {
    link: Option<Link>,
    fields: BTreeMap<String, Param>,
    pub version: String,
    pub values: Values,
}

impl Mic {
    pub fn open() -> Result<Self> {
        let mut link = Link::open(Model::Mic)?;
        let fields = fields(link.version);
        let mut values = Values::new();
        for (name, setting) in &fields {
            let v = setting
                .read(&mut link)
                .with_context(|| format!("Reading {name}"))?;
            values.insert(name.clone(), v);
        }
        Ok(Self {
            version: link.firmware(),
            link: Some(link),
            fields,
            values,
        })
    }
    pub fn location(&self) -> Option<(u8, u8)> {
        self.link.as_ref().map(Link::location)
    }
    pub fn demo() -> Self {
        let fields = fields(0x120000bc);
        let values = fields.iter().map(|(k, f)| (k.clone(), f.demo)).collect();
        Self {
            version: "1.2.0.188".into(),
            link: None,
            fields,
            values,
        }
    }
    pub fn edit(&mut self, id: &str, value: f32) -> Result<()> {
        let param = self.fields.get(id).context("Unknown microphone control")?;
        param.encode(value)?;
        if self.values.get(id) == Some(&value) {
            return Ok(());
        }
        let actual = match &mut self.link {
            Some(link) => param.write(link, value)?,
            None => value,
        };
        self.values.insert(id.to_string(), actual);
        Ok(())
    }
    pub fn refresh(&mut self) -> Result<()> {
        if let Some(link) = self.link.as_mut() {
            let next = self
                .fields
                .iter()
                .map(|(k, p)| Ok((k.clone(), p.read(link)?)))
                .collect::<Result<Values>>()?;
            self.values = next;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema_is_bijective_and_round_trips() {
        for version in [0x120000bc, 0x13000001] {
            let mut used = std::collections::BTreeSet::new();
            for (name, p) in fields(version) {
                assert!(used.insert(p.address), "{name} duplicates a key");
                let mut packet = p.packet(p.demo).unwrap();
                assert_eq!(p.response(&packet).unwrap(), p.demo);
                assert!(p.encode(p.hi + 2.).is_err());
                assert!(p.encode(p.lo - 1.).is_err());
                assert!(p.encode(f32::NAN).is_err());
                assert!(p.response(&packet[..7]).is_err());
                packet[2] ^= 1;
                assert!(p.response(&packet).is_err());
            }
        }
    }
    #[test]
    fn replies_from_mic_1_2() {
        let p = fields(0x120000bc);
        assert_eq!(
            p["gain"].response(&[10, 0, 0, 164, 12, 0, 0, 0]).unwrap(),
            12.
        );
        assert_eq!(
            p["headphones"]
                .response(&[0, 4, 0, 164, 0, 0, 160, 193])
                .unwrap(),
            -20.
        );
        assert_eq!(p["color"].encode(0xff0055 as f32).unwrap(), [85, 0, 255, 0]);
        assert_eq!(
            p["eq.1.8.q"].packet(1.).unwrap(),
            [2, 132, 1, 0xa4, 0, 0, 128, 63]
        );
        assert_eq!(
            p["gain"].packet(12.).unwrap(),
            [10, 0, 0, 0xa4, 12, 0, 0, 0]
        );
        assert_eq!(
            p["headphones"].packet(-20.).unwrap(),
            [0, 4, 0, 0xa4, 0, 0, 160, 193]
        );
        assert!(p["light"].encode(3.).is_err());
        assert!(p["noise"].encode(0.5).is_err());
    }
    #[test]
    fn demo_edits_are_scoped_and_validated() {
        let mut mic = Mic::demo();
        assert!(mic.edit("unknown", 1.).is_err());
        assert!(mic.edit("gain", 99.).is_err());
        mic.edit("gain", 14.).unwrap();
        assert_eq!(mic.values["gain"], 14.);
        assert_eq!(Mic::demo().values["gain"], 11.);
    }
}
