//! Only user-created routing and display preferences are stored on disk.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Layout {
    #[default]
    Faders,
    Dials,
    BigType,
    Focus,
    Hybrid,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub targets: Vec<String>,
    pub name: String,
    pub color: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub knobs: [Binding; 4],
    pub layout: Layout,
    pub brightness: u8,
    pub dim: u16,
    pub step: u8,
    pub alternate: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            knobs: ["output", "beacn-mic", "app:chromium", "app:discord"].map(|source| Binding {
                targets: vec![source.to_owned()],
                name: String::new(),
                color: match source {
                    "output" => 0x86e5c5,
                    "beacn-mic" => 0xffb58c,
                    "app:chromium" => 0x8dabff,
                    _ => 0xd5a7fc,
                },
            }),
            layout: Layout::Faders,
            brightness: 42,
            dim: 180,
            step: 2,
            alternate: String::new(),
        }
    }
}

pub fn path() -> Result<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .context("Missing home directory")?;
    Ok(base.join("beacn/mix.json"))
}

impl Settings {
    pub fn check(&self) -> Result<()> {
        ensure!(
            (1..=100).contains(&self.brightness),
            "Brightness must be 1–100%"
        );
        ensure!(
            self.dim == 0 || (30..=300).contains(&self.dim),
            "Use 30–300 seconds or disable dimming"
        );
        ensure!((1..=10).contains(&self.step), "Step must be 1–10%");
        for knob in &self.knobs {
            ensure!(
                knob.color <= 0xffffff && knob.color.to_be_bytes()[1..].iter().any(|x| *x >= 90),
                "Choose a visible knob color"
            );
            ensure!(
                knob.name.chars().count() <= 24 && !knob.name.contains(char::is_control),
                "Use a label of up to 24 characters"
            );
            ensure!(knob.targets.len() <= 16, "Choose up to 16 sources per knob");
            let mut unique = std::collections::HashSet::new();
            let mut classes = std::collections::HashSet::new();
            for key in &knob.targets {
                ensure!(unique.insert(key), "Duplicate source");
                ensure!(
                    key.len() <= 512 && !key.contains(char::is_control),
                    "Invalid source name"
                );
                classes.insert(match key.as_str() {
                    "apps" | "browser" | "music" => "app",
                    key if key.starts_with("app:") && key.len() > 4 => "app",
                    "output" | "input" | "beacn-mic" | "beacn-phones" | "monitor" => key.as_str(),
                    key if key.starts_with("device:") => key,
                    _ => anyhow::bail!("Unknown audio source"),
                });
            }
            ensure!(
                classes.len() <= 1,
                "Choose one device or a group of applications"
            );
        }
        ensure!(
            self.alternate.is_empty()
                || self.alternate == "beacn-phones"
                || (self.alternate.starts_with("device:") && self.alternate.len() == 23),
            "Invalid alternate output"
        );
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self> {
        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        ensure!(data.len() < 65536, "Mix settings too large");
        let settings: Self = serde_json::from_slice(&data)?;
        settings.check()?;
        Ok(settings)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.check()?;
        fs::create_dir_all(path.parent().context("Missing config directory")?)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| -> Result<()> {
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.write_all(b"\n")?;
            file.sync_data()?;
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn older_profiles_keep_their_controls_and_get_faders() {
        let old: Settings = serde_json::from_str(r#"{"brightness":73,"step":4}"#).unwrap();
        assert_eq!(old.layout, Layout::Faders);
        assert_eq!((old.brightness, old.step), (73, 4));
        assert!(serde_json::from_str::<Settings>(r#"{"layout":"unknown"}"#).is_err());
    }
    #[test]
    fn survives_restart_without_including_mic_settings() {
        let dir = env::temp_dir().join(format!("beacn-config-test-{}", std::process::id()));
        let file = dir.join("mix.json");
        let mut cfg = Settings::default();
        cfg.knobs[2].name = "Web".into();
        cfg.layout = Layout::BigType;
        cfg.save(&file).unwrap();
        let saved = fs::read_to_string(&file).unwrap();
        assert!(!saved.contains("gain"));
        assert_eq!(cfg, Settings::load(&file).unwrap());
        cfg.knobs[2].targets.push("beacn-mic".into());
        assert!(cfg.save(&file).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), saved);
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
