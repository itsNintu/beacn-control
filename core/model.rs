use crate::{
    audio::{Action, Driver, Graph, Kind},
    display::{Frame, Strip},
    mic::Mic,
    mix::{Event, Scene},
    settings::{self, Settings},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Instant};

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    Level { knob: usize, value: u8 },
    // Turned over, or as `muted` says.
    Mute { knob: usize, muted: Option<bool> },
    SourceLevel { key: String, value: u8 },
    SourceMute { key: String, muted: Option<bool> },
    Mic { id: String, value: f32 },
    Bind { knob: usize, targets: Vec<String> },
    Rename { knob: usize, name: String },
    Color { knob: usize, color: u32 },
    Layout { value: settings::Layout },
    Dim { value: u16 },
    Brightness { value: u8 },
    Step { value: u8 },
    Default { key: String },
    Alternate { key: String },
    Switch,
    Refresh,
    Reset { knob: usize },
    Status,
}

#[derive(Debug, Serialize)]
struct Choice {
    key: String,
    label: String,
    kind: &'static str,
    primary: bool,
    live: bool,
    level: u8,
    muted: bool,
}

pub struct Model {
    pub demo: bool,
    pub graph: Graph,
    pub driver: Option<Driver>,
    pub settings: Settings,
    pub mic: Option<Mic>,
    pub mix_version: String,
    pub mix_error: String,
    pub mic_error: String,
    monitor_restore: Option<f32>,
    last_knob: Option<(usize, Instant)>,
}

impl Model {
    pub fn new(demo: bool) -> Result<Self> {
        Ok(Self {
            demo,
            graph: if demo {
                Graph::demo()
            } else {
                Graph::default()
            },
            driver: None,
            settings: if demo {
                Settings::default()
            } else {
                Settings::load(&settings::path()?)?
            },
            mic: demo.then(Mic::demo),
            mix_version: if demo {
                "1.2.0.83".into()
            } else {
                String::new()
            },
            mix_error: String::new(),
            mic_error: String::new(),
            monitor_restore: None,
            last_knob: None,
        })
    }
    pub fn attach(&mut self, mic: Option<Mic>) {
        self.monitor_restore = None;
        self.mic = mic;
    }
    fn choice(&self, key: &str) -> Choice {
        let mut matching = self
            .graph
            .nodes()
            .filter(|node| self.graph.matches(node, key));
        let first = matching.next();
        let label = match key {
            "output" => "Output",
            "input" => "Input",
            "beacn-mic" => "BEACN Mic",
            "beacn-phones" => "BEACN Headphones",
            "apps" => "All apps",
            "browser" => "Browser",
            "music" => "Music",
            "monitor" => "Mic monitor",
            "app:discord" => "Discord",
            "app:chromium" => "Chromium",
            "app:spotify" => "Spotify",
            _ => first
                .map(|n| n.label.as_str())
                .unwrap_or_else(|| key.strip_prefix("app:").unwrap_or("Unavailable")),
        };
        let kind = match key {
            "output" | "input" | "monitor" => "follow",
            "apps" | "browser" | "music" => "group",
            "beacn-mic" => "input",
            "beacn-phones" => "output",
            _ if key.starts_with("app:") => "app",
            _ if first.is_some_and(|n| n.kind == Kind::Input) => "input",
            _ => "output",
        };
        let mut result = Choice {
            key: key.to_string(),
            label: label.to_string(),
            kind,
            live: first.is_some(),
            level: 0,
            muted: false,
            primary: false,
        };
        if key == "monitor" {
            if let Some(value) = self.mic.as_ref().and_then(|m| m.values.get("monitor")) {
                result.live = true;
                result.level = monitor_percent(*value);
                result.muted = *value <= -100.;
            }
        } else if let Some(node) = first {
            result.primary = self.graph.is_default(node);
            result.muted = node.muted;
            result.level = node.percent();
            for n in matching {
                result.muted &= n.muted;
                result.level = result.level.max(n.percent());
            }
        }
        result
    }
    fn choices(&self) -> Vec<Choice> {
        let mut choices = BTreeMap::new();
        let mut add = |key: &str| {
            choices
                .entry(key.to_string())
                .or_insert_with(|| self.choice(key));
        };
        for key in [
            "output",
            "input",
            "beacn-mic",
            "beacn-phones",
            "monitor",
            "browser",
            "music",
            "apps",
            "app:chromium",
            "app:discord",
            "app:spotify",
        ] {
            add(key);
        }
        for n in self.graph.nodes() {
            add(&n.key);
        }
        for k in &self.settings.knobs {
            for key in &k.targets {
                add(key);
            }
        }
        choices.into_values().collect()
    }
    pub fn frame(&self) -> Frame {
        self.settings.knobs.each_ref().map(|binding| {
            let mut live = false;
            let mut level = 0;
            let mut muted = true;
            let mut title = String::from("Unassigned");
            let mut icon = "audio-waveform";
            for (index, key) in binding.targets.iter().enumerate() {
                let s = self.choice(key);
                if s.live {
                    live = true;
                    level = level.max(s.level);
                    muted &= s.muted;
                }
                if index == 0 {
                    title = s.label;
                    icon = match key.as_str() {
                        "beacn-phones" | "monitor" => "headphone",
                        "input" => "mic",
                        "output" => "volume-3",
                        "music" | "app:spotify" => "music",
                        "browser" | "app:chromium" | "app:firefox" | "app:brave"
                        | "app:google chrome" => "globe",
                        "app:discord" | "app:slack" | "app:zoom" => "message",
                        _ if s.kind == "input" => "mic",
                        _ if s.kind == "output" => "volume-3",
                        _ => "audio-waveform",
                    };
                }
            }
            if binding.targets.len() > 1 {
                title = format!("{} apps", binding.targets.len());
                icon = "audio-waveform";
            }
            if !binding.name.is_empty() {
                title = binding.name.clone();
            }
            Strip {
                title,
                icon: icon.into(),
                color: binding.color,
                level,
                muted: live && muted,
                live,
            }
        })
    }
    pub fn scene(&self) -> Scene {
        Scene {
            frame: self.frame(),
            layout: self.settings.layout,
            last_knob: self.last_knob,
            brightness: self.settings.brightness,
            dim_seconds: self.settings.dim,
        }
    }
    pub fn snapshot(&self) -> Value {
        json!({
            "demo":self.demo,"knobs":self.frame(),"settings":self.settings,
            "choices":self.choices(),"mix":self.mix_version,"mixError":self.mix_error,
            "mic":self.mic.as_ref().map(|m|&m.version).unwrap_or(&String::new()),
            "values":self.mic.as_ref().map(|m|&m.values),"micError":self.mic_error,
            "audioError":self.graph.error,
        })
    }
    fn edit(&mut self, id: &str, value: f32) -> Result<()> {
        self.mic
            .as_mut()
            .context("BEACN Mic disconnected")?
            .edit(id, value)?;
        if id == "monitor" {
            self.monitor_restore = None;
        }
        Ok(())
    }
    fn level(&mut self, targets: &[String], value: u8) -> Result<()> {
        ensure!(value <= 100, "Volume cannot exceed 100%");
        if is_monitor(targets) {
            return self.edit("monitor", monitor_db(value));
        }
        self.graph
            .send(targets, Action::Level(value), self.driver.as_ref())
    }
    fn mute(&mut self, targets: &[String], muted: bool) -> Result<()> {
        if is_monitor(targets) {
            let old = self
                .mic
                .as_ref()
                .and_then(|m| m.values.get("monitor"))
                .copied()
                .context("Mic monitor offline")?;
            // As asked already. The level to go back to stays what it was.
            if muted == (old <= -100.) {
                return Ok(());
            }
            let new = if muted {
                -100.
            } else {
                self.monitor_restore
                    .context("Raise the monitor level to unmute")?
            };
            self.edit("monitor", new)?;
            self.monitor_restore = muted.then_some(old);
            return Ok(());
        }
        self.graph
            .send(targets, Action::Mute(muted), self.driver.as_ref())
    }
    fn switch(&mut self, key: String) -> Result<()> {
        let device = self.choice(&key);
        ensure!(
            device.live && matches!(device.kind, "output" | "input"),
            "Select an available device"
        );
        if device.primary {
            return Ok(());
        }
        let old = self
            .graph
            .nodes()
            .find(|n| n.kind == Kind::Output && self.graph.is_default(n))
            .map(|n| n.key.clone());
        self.graph
            .send(&[key], Action::Default, self.driver.as_ref())?;
        if device.kind == "output"
            && let Some(old) = old
        {
            let mut next = self.settings.clone();
            next.alternate = old;
            self.commit(next)?;
        }
        Ok(())
    }
    fn commit(&mut self, next: Settings) -> Result<()> {
        next.check()?;
        if next != self.settings {
            if !self.demo {
                next.save(&settings::path()?)?;
            }
            if next.layout != self.settings.layout {
                self.last_knob = None;
            }
            self.settings = next;
        }
        Ok(())
    }
    pub fn apply(&mut self, c: Command) -> Result<()> {
        let mut next = self.settings.clone();
        use Command::*;
        match c {
            Level { knob, value } => {
                self.level(
                    &next.knobs.get(knob).context("Invalid knob")?.targets,
                    value,
                )?;
                self.last_knob = Some((knob, Instant::now()));
                return Ok(());
            }
            Mute { knob, muted } => {
                let targets = &next.knobs.get(knob).context("Invalid knob")?.targets;
                self.mute(targets, muted.unwrap_or(!self.frame()[knob].muted))?;
                self.last_knob = Some((knob, Instant::now()));
                return Ok(());
            }
            SourceLevel { key, value } => return self.level(&[key], value),
            SourceMute { key, muted } => {
                let mute = muted.unwrap_or(!self.choice(&key).muted);
                return self.mute(&[key], mute);
            }
            Mic { id, value } => return self.edit(&id, value),
            Bind { knob, targets } => {
                next.knobs.get_mut(knob).context("Invalid knob")?.targets = targets
            }
            Rename { knob, name } => {
                next.knobs.get_mut(knob).context("Invalid knob")?.name = name.trim().into()
            }
            Color { knob, color } => {
                next.knobs.get_mut(knob).context("Invalid knob")?.color = color
            }
            Reset { knob } => {
                *next.knobs.get_mut(knob).context("Invalid knob")? = Settings::default()
                    .knobs
                    .get(knob)
                    .context("Invalid knob")?
                    .clone()
            }
            Layout { value } => next.layout = value,
            Brightness { value } => next.brightness = value,
            Dim { value } => next.dim = value,
            Step { value } => next.step = value,
            Default { key } => return self.switch(key),
            Alternate { key } => {
                if !key.is_empty() {
                    let c = self.choice(&key);
                    ensure!(
                        c.live && c.kind == "output" && !c.primary,
                        "Choose a second output"
                    );
                }
                next.alternate = key;
            }
            Switch => {
                if next.alternate.is_empty() {
                    bail!("Choose an alternate output first");
                }
                return self.switch(next.alternate);
            }
            Refresh => {
                if let Some(mic) = &mut self.mic {
                    mic.refresh()?;
                }
            }
            Status => {}
        }
        self.commit(next)
    }
    pub fn physical(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Click(knob) => self.apply(Command::Mute { knob, muted: None }),
            Event::Turn(knob, delta) => {
                let old = self.frame()[knob].level;
                let value =
                    (old as i16 + delta as i16 * self.settings.step as i16).clamp(0, 100) as u8;
                self.apply(Command::Level { knob, value })
            }
            Event::SwitchOutput => self.apply(Command::Switch),
            Event::Online(version) => {
                self.mix_version = version;
                self.mix_error.clear();
                Ok(())
            }
            Event::Offline(message) => {
                self.mix_version.clear();
                self.mix_error = message;
                Ok(())
            }
        }
    }
}
fn is_monitor(targets: &[String]) -> bool {
    matches!(targets,[one] if one=="monitor")
}
fn monitor_percent(v: f32) -> u8 {
    ((v + 100.) * 100. / 106.).round().clamp(0., 100.) as u8
}
fn monitor_db(v: u8) -> f32 {
    v as f32 * 106. / 100. - 100.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knob_flow_uses_real_model() {
        let mut m = Model::new(true).unwrap();
        m.physical(Event::Turn(1, -2)).unwrap();
        assert_eq!(m.frame()[1].level, 80);
        m.physical(Event::Click(1)).unwrap();
        assert!(m.frame()[1].muted);
        m.physical(Event::Turn(1, 127)).unwrap();
        assert_eq!(m.frame()[1].level, 100);
        assert!(m.frame()[1].muted);
        m.apply(Command::Bind {
            knob: 3,
            targets: vec!["app:discord".into(), "app:spotify".into()],
        })
        .unwrap();
        m.physical(Event::Click(3)).unwrap();
        assert!(m.choice("app:spotify").muted);
        assert!(m.choice("app:discord").muted);
        let mute = |knob, muted| Command::Mute { knob, muted };
        assert!(m.apply(mute(4, None)).is_err());
        assert!(m.apply(mute(4, Some(true))).is_err());
        // Asked for by name, a mute stays one however often it is repeated.
        for muted in [true, true, false, false, true] {
            m.apply(mute(1, Some(muted))).unwrap();
            assert_eq!(m.frame()[1].muted, muted);
            let key = "beacn-mic".to_owned();
            let muted = Some(muted);
            m.apply(Command::SourceMute { key, muted }).unwrap();
            assert_eq!(Some(m.choice("beacn-mic").muted), muted);
        }
    }
    #[test]
    fn switching_is_opt_in_and_reversible() {
        let mut m = Model::new(true).unwrap();
        assert!(m.physical(Event::SwitchOutput).is_err());
        let other = m
            .choices()
            .into_iter()
            .find(|c| c.kind == "output" && !c.primary)
            .unwrap()
            .key;
        m.apply(Command::Alternate { key: other }).unwrap();
        m.physical(Event::SwitchOutput).unwrap();
        assert_eq!(m.frame()[0].level, 35);
        m.physical(Event::SwitchOutput).unwrap();
        assert_eq!(m.frame()[0].level, 46);
    }
    #[test]
    fn monitor_stays_muted_until_explicit_restore() {
        let mut m = Model::new(true).unwrap();
        m.apply(Command::Bind {
            knob: 0,
            targets: vec!["monitor".into()],
        })
        .unwrap();
        let old = m.frame()[0].level;
        m.physical(Event::Click(0)).unwrap();
        assert!(m.frame()[0].muted);
        m.physical(Event::Click(0)).unwrap();
        assert_eq!(m.frame()[0].level, old);
        for muted in [true, true, false, false] {
            m.apply(Command::Mute {
                knob: 0,
                muted: Some(muted),
            })
            .unwrap();
            assert_eq!(m.frame()[0].muted, muted);
        }
        assert_eq!(m.frame()[0].level, old);
    }
}
