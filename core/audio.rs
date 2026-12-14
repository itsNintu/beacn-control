//! Event-driven playback, capture device and application control through
//! PipeWire's Pulse server. No PCM streams are opened by this process.
use anyhow::{Context as _, Result, bail, ensure};
use crossbeam_channel::{Receiver, Sender, unbounded};
use libpulse_binding as pulse;
use pulse::{
    callbacks::ListResult,
    context::{
        Context, FlagSet, State,
        introspect::{SinkInfo, SinkInputInfo, SourceInfo},
        subscribe::{Facility, InterestMaskSet as Mask, Operation},
    },
    def::PortAvailable,
    mainloop::{api::Mainloop as _, events::io::FlagSet as Io, standard::Mainloop},
    volume::{ChannelVolumes, Volume},
};
use serde::Serialize;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    rc::Rc,
    thread,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Output,
    Input,
    App,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    index: u32,
    raw: String,
    pub key: String,
    pub label: String,
    level: ChannelVolumes,
    pub muted: bool,
}

pub enum Update {
    Put(Node),
    Remove(Kind, u32),
    Defaults(String, String),
    Rejected,
    Offline(String),
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Level(u8),
    Mute(bool),
    Default,
}

type Job = (Node, Action);
#[derive(Default)]
pub struct Graph {
    nodes: BTreeMap<(Kind, u32), Node>,
    output: String,
    input: String,
    pub error: String,
}

impl Graph {
    pub fn demo() -> Self {
        let mut graph = Self {
            output: "phones".into(),
            input: "mic".into(),
            ..Self::default()
        };
        for (i, (kind, key, label, level)) in [
            (Kind::Output, "phones", "BEACN Mic Headphones", 46),
            (Kind::Output, "speaker", "Laptop Speakers", 35),
            (Kind::Input, "mic", "BEACN Mic Microphone", 84),
            (Kind::Input, "webcam", "Webcam", 40),
            (Kind::App, "chromium", "Chromium", 38),
            (Kind::App, "discord", "Discord", 68),
            (Kind::App, "spotify", "Spotify", 55),
        ]
        .into_iter()
        .enumerate()
        {
            let mut cv = ChannelVolumes::default();
            cv.set(2, to_volume(level));
            graph.apply(Update::Put(Node::new(
                kind, i as u32, key, label, cv, false,
            )));
        }
        graph
    }
    pub fn apply(&mut self, change: Update) {
        match change {
            Update::Put(node) => {
                self.nodes.insert((node.kind, node.index), node);
            }
            Update::Remove(k, i) => {
                self.nodes.remove(&(k, i));
            }
            Update::Defaults(out, input) => {
                self.output = out;
                self.input = input;
                self.error.clear();
            }
            Update::Offline(error) => {
                *self = Self {
                    error,
                    ..Self::default()
                };
            }
            Update::Rejected => {}
        }
    }
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }
    pub fn is_default(&self, n: &Node) -> bool {
        match n.kind {
            Kind::Output => self.output == n.raw,
            Kind::Input => self.input == n.raw,
            Kind::App => false,
        }
    }
    pub fn matches(&self, n: &Node, target: &str) -> bool {
        match target {
            "output" => n.kind == Kind::Output && self.is_default(n),
            "input" => n.kind == Kind::Input && self.is_default(n),
            "apps" => n.kind == Kind::App,
            "browser" => matches!(
                n.key.as_str(),
                "app:chromium"
                    | "app:firefox"
                    | "app:brave"
                    | "app:google chrome"
                    | "app:zen"
                    | "app:chrome"
                    | "app:vivaldi"
            ),
            "music" => matches!(
                n.key.as_str(),
                "app:spotify"
                    | "app:vlc"
                    | "app:mpv"
                    | "app:rhythmbox"
                    | "app:tidal"
                    | "app:music"
                    | "app:cmus"
            ),
            _ => target == n.key,
        }
    }
    pub fn send(
        &mut self,
        targets: &[String],
        action: Action,
        driver: Option<&Driver>,
    ) -> Result<()> {
        let matched: Vec<_> = self
            .nodes()
            .filter(|n| targets.iter().any(|target| self.matches(n, target)))
            .map(|n| (n.kind, n.index))
            .collect();
        ensure!(!matched.is_empty(), "Audio source unavailable");
        if matches!(action, Action::Default) {
            ensure!(
                matched.len() == 1 && matched[0].0 != Kind::App,
                "Choose a specific audio device"
            );
        }
        for id in matched {
            let n = self.nodes.get_mut(&id).unwrap();
            if let Some(port) = driver {
                port.send((n.clone(), action))?;
            }
            match action {
                Action::Default if n.kind == Kind::Output => self.output = n.raw.clone(),
                Action::Default => self.input = n.raw.clone(),
                Action::Level(percent) => {
                    n.level.scale(to_volume(percent));
                }
                Action::Mute(m) => n.muted = m,
            }
        }
        Ok(())
    }
}

fn to_volume(percent: u8) -> Volume {
    Volume((Volume::NORMAL.0 * percent.min(100) as u32 + 50) / 100)
}
fn hardware_label(label: &str) -> String {
    // Put the connector early so similar HDMI names remain distinguishable.
    let short = label
        .rsplit_once(" HD Audio ")
        .map_or(label, |(_, tail)| tail);
    short
        .split_whitespace()
        .filter(|s| !(s.len() >= 8 && s.bytes().all(|x| x.is_ascii_hexdigit())))
        .map(|s| s.trim_end_matches('_'))
        .collect::<Vec<_>>()
        .join(" ")
}
fn device_key(raw: &str) -> String {
    // A stable identifier keeps serial numbers out of profiles and UI snapshots.
    let hash = raw.as_bytes().iter().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ (*b as u64)).wrapping_mul(0x100000001b3)
    });
    format!("device:{hash:016x}")
}

impl Node {
    pub fn percent(&self) -> u8 {
        ((self.level.max().0 as f32 / Volume::NORMAL.0 as f32 * 100.)
            .round()
            .clamp(0., 100.)) as u8
    }
    fn new(
        kind: Kind,
        index: u32,
        raw: &str,
        label: &str,
        level: ChannelVolumes,
        muted: bool,
    ) -> Self {
        let label = label.trim();
        let beacn = raw.contains("BEACN_BEACN_Mic") || label.starts_with("BEACN Mic ");
        let (key, name) = match kind {
            Kind::App => (format!("app:{}", label.to_lowercase()), label),
            Kind::Output if beacn => ("beacn-phones".into(), "BEACN Headphones"),
            Kind::Input if beacn => ("beacn-mic".into(), "BEACN Mic"),
            _ => (device_key(raw), label),
        };
        Self {
            kind,
            index,
            raw: raw.into(),
            key,
            label: if kind == Kind::App {
                name.into()
            } else {
                hardware_label(name)
            },
            level,
            muted,
        }
    }
}

fn sink(info: &SinkInfo) -> Update {
    if info
        .active_port
        .as_ref()
        .is_some_and(|p| p.available == PortAvailable::No)
    {
        return Update::Remove(Kind::Output, info.index);
    }
    Update::Put(Node::new(
        Kind::Output,
        info.index,
        info.name.as_deref().unwrap_or_default(),
        info.description.as_deref().unwrap_or("Speakers"),
        info.volume,
        info.mute,
    ))
}
fn source(info: &SourceInfo) -> Update {
    if info.monitor_of_sink.is_some()
        || info
            .active_port
            .as_ref()
            .is_some_and(|p| p.available == PortAvailable::No)
    {
        return Update::Remove(Kind::Input, info.index);
    }
    Update::Put(Node::new(
        Kind::Input,
        info.index,
        info.name.as_deref().unwrap_or_default(),
        info.description.as_deref().unwrap_or("Microphone"),
        info.volume,
        info.mute,
    ))
}
fn app(info: &SinkInputInfo) -> Update {
    let label = info
        .proplist
        .get_str("application.name")
        .or_else(|| info.proplist.get_str("application.process.binary"));
    if let Some(label) =
        label.filter(|s| !s.trim().is_empty() && s.len() <= 128 && !s.contains(char::is_control))
        && info.has_volume
        && info.volume_writable
    {
        return Update::Put(Node::new(
            Kind::App,
            info.index,
            "",
            &label,
            info.volume,
            info.mute,
        ));
    }
    Update::Remove(Kind::App, info.index)
}

fn request(ctx: &Context, events: &Sender<Update>, kind: Facility, index: Option<u32>) {
    let api = ctx.introspect();
    let tx = events.clone();
    macro_rules! query {
        ($all:ident,$one:ident,$decode:ident) => {{
            if let Some(i) = index {
                api.$one(i, move |r| {
                    if let ListResult::Item(item) = r {
                        let _ = tx.send($decode(item));
                    }
                });
            } else {
                api.$all(move |r| {
                    if let ListResult::Item(item) = r {
                        let _ = tx.send($decode(item));
                    }
                });
            }
        }};
    }
    match kind {
        Facility::Sink => query!(get_sink_info_list, get_sink_info_by_index, sink),
        Facility::Source => query!(get_source_info_list, get_source_info_by_index, source),
        Facility::SinkInput => query!(get_sink_input_info_list, get_sink_input_info, app),
        Facility::Server => {
            api.get_server_info(move |s| {
                let _ = tx.send(Update::Defaults(
                    s.default_sink_name.as_deref().unwrap_or_default().into(),
                    s.default_source_name.as_deref().unwrap_or_default().into(),
                ));
            });
        }
        _ => {}
    }
}

fn perform(ctx: &mut Context, (n, change): Job, events: &Sender<Update>) {
    let mut api = ctx.introspect();
    let events = events.clone();
    let done = move |ok: bool| {
        if !ok {
            let _ = events.send(Update::Rejected);
        }
    };
    let idx = n.index;
    match change {
        Action::Level(p) => {
            let mut level = n.level;
            level.scale(to_volume(p));
            let cb = Some(Box::new(done) as Box<dyn FnMut(bool)>);
            match n.kind {
                Kind::Output => api.set_sink_volume_by_index(idx, &level, cb),
                Kind::Input => api.set_source_volume_by_index(idx, &level, cb),
                Kind::App => api.set_sink_input_volume(idx, &level, cb),
            };
        }
        Action::Mute(m) => {
            let cb = Some(Box::new(done) as Box<dyn FnMut(bool)>);
            match n.kind {
                Kind::Output => api.set_sink_mute_by_index(idx, m, cb),
                Kind::Input => api.set_source_mute_by_index(idx, m, cb),
                Kind::App => api.set_sink_input_mute(idx, m, cb),
            };
        }
        Action::Default => {
            match n.kind {
                Kind::Output => ctx.set_default_sink(&n.raw, done),
                Kind::Input => ctx.set_default_source(&n.raw, done),
                Kind::App => return,
            };
        }
    }
}

/// A wakeup FD lets libpulse block between changes, even with no audio playing.
pub struct Driver {
    commands: Sender<Job>,
    wake: UnixStream,
}
impl Driver {
    pub fn spawn(events: Sender<Update>) -> Result<Self> {
        let (wake, reader) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        let (commands, jobs) = unbounded();
        thread::Builder::new().name("audio".into()).spawn(move || {
            if let Err(err) = run(reader, jobs, &events) {
                let _ = events.send(Update::Offline(err.to_string()));
            }
        })?;
        Ok(Self { commands, wake })
    }
    fn send(&self, job: Job) -> Result<()> {
        self.commands
            .send(job)
            .map_err(|_| anyhow::anyhow!("Audio offline"))?;
        match (&self.wake).write(&[1]) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            result => {
                result?;
                Ok(())
            }
        }
    }
}

fn run(mut reader: UnixStream, jobs: Receiver<Job>, events: &Sender<Update>) -> Result<()> {
    let mut main = Mainloop::new().context("Audio main loop unavailable")?;
    let mut ctx = Context::new(&main, "BEACN Control").context("Audio server unavailable")?;
    let _wake = main
        .new_io_event(
            reader.as_raw_fd(),
            Io::INPUT,
            Box::new(move |_, _, _| {
                let _ = reader.read(&mut [0u8; 256]);
            }),
        )
        .context("Cannot watch command channel")?;
    ctx.connect(None, FlagSet::NOAUTOSPAWN, None)
        .map_err(|_| anyhow::anyhow!("Cannot connect to audio server"))?;
    let changed = Rc::new(RefCell::new(Vec::new()));
    let queue = changed.clone();
    ctx.set_subscribe_callback(Some(Box::new(move |kind, op, id| {
        if let (Some(k), Some(o)) = (kind, op) {
            queue.borrow_mut().push((k, o, id));
        }
    })));
    let mut initial = true;
    loop {
        ensure!(main.iterate(true).is_success(), "Audio server disconnected");
        match ctx.get_state() {
            State::Terminated | State::Failed => bail!("Audio server disconnected"),
            State::Ready => {}
            _ => continue,
        }
        if initial {
            ctx.subscribe(
                Mask::SINK | Mask::SOURCE | Mask::SINK_INPUT | Mask::SERVER,
                |_| {},
            );
            for kind in [
                Facility::Server,
                Facility::Sink,
                Facility::Source,
                Facility::SinkInput,
            ] {
                request(&ctx, events, kind, None);
            }
            initial = false;
        }
        for (facility, op, id) in changed.borrow_mut().drain(..) {
            if op == Operation::Removed {
                let k = match facility {
                    Facility::Source => Kind::Input,
                    Facility::Sink => Kind::Output,
                    Facility::SinkInput => Kind::App,
                    _ => continue,
                };
                let _ = events.send(Update::Remove(k, id));
            } else {
                request(&ctx, events, facility, Some(id));
            }
        }
        loop {
            match jobs.try_recv() {
                Ok(job) => perform(&mut ctx, job, events),
                Err(crossbeam_channel::TryRecvError::Disconnected) => return Ok(()),
                Err(_) => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_fixed_targets_follow_the_correct_endpoint() {
        let mut g = Graph::demo();
        let speaker = g
            .nodes()
            .find(|n| n.label.contains("Speakers"))
            .unwrap()
            .key
            .clone();
        g.send(&[speaker], Action::Default, None).unwrap();
        g.send(&["output".into()], Action::Level(23), None).unwrap();
        let phones = g.nodes().find(|n| n.key == "beacn-phones").unwrap();
        assert_eq!(phones.percent(), 46);
        assert_eq!(
            g.nodes()
                .find(|n| g.matches(n, "output"))
                .unwrap()
                .percent(),
            23
        );
    }
    #[test]
    fn app_mutes_do_not_affect_the_microphone() {
        let mut g = Graph::demo();
        g.send(
            &["browser".into(), "app:discord".into()],
            Action::Mute(true),
            None,
        )
        .unwrap();
        assert_eq!(g.nodes().filter(|n| n.muted).count(), 2);
        assert!(!g.nodes().find(|n| n.key == "beacn-mic").unwrap().muted);
        assert!(
            g.send(&["app:offline".into()], Action::Level(50), None)
                .is_err()
        );
    }
}
