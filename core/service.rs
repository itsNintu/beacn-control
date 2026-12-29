//! One hardware owner per login. A local socket lets the desktop and the
//! top bar share live state without starting separate USB sessions.
use crate::{
    audio::{Driver, Update},
    mic::Mic,
    mix::{Event, Mixer},
    model::{Command, Model},
    usb,
};
use anyhow::{Context, Result, ensure};
use crossbeam_channel::{Receiver, Sender, after, bounded, never, select, unbounded};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::HashMap,
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
const MAX_REQUEST: u64 = 8192;

pub fn socket() -> Result<PathBuf> {
    let root = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR missing")?);
    ensure!(
        root.is_absolute() && root.metadata()?.permissions().mode() & 0o077 == 0,
        "Expected a private XDG_RUNTIME_DIR"
    );
    Ok(root.join("beacn-control.sock"))
}
pub fn parse(input: &str) -> Result<Command> {
    ensure!(input.len() < MAX_REQUEST as usize, "Request too large");
    serde_json::from_str(input).context("Invalid request")
}
pub fn reply(result: Result<()>, model: &Model) -> Value {
    let mut value = model.snapshot();
    if let Err(err) = result {
        value["error"] = json!(format!("{err:#}"));
    }
    value
}
/// The same line in ASCII. The dropdown reads the pipe in pieces and decodes
/// each by itself, so none may end inside a character.
pub fn ascii(line: &str) -> Cow<'_, str> {
    if line.is_ascii() {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len() * 2);
    for character in line.chars() {
        if character.is_ascii() {
            out.push(character);
            continue;
        }
        for unit in character.encode_utf16(&mut [0; 2]) {
            out.push_str(&format!("\\u{unit:04x}"));
        }
    }
    Cow::Owned(out)
}
pub fn demo() -> Result<()> {
    let mut model = Model::new(true)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", ascii(&model.snapshot().to_string()))?;
    for request in io::stdin().lock().lines() {
        let line = request?;
        if line == "close" {
            break;
        }
        let result = parse(&line).and_then(|cmd| model.apply(cmd));
        writeln!(out, "{}", ascii(&reply(result, &model).to_string()))?;
        out.flush()?;
    }
    Ok(())
}

enum Incoming {
    New(u64, UnixStream),
    Line(u64, String),
    Gone(u64),
}
struct Client {
    stream: UnixStream,
    watch: bool,
}
impl Client {
    fn send(&mut self, s: &str) -> bool {
        self.stream
            .write_all(s.as_bytes())
            .and_then(|_| self.stream.write_all(b"\n"))
            .is_ok()
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
fn read_client(id: u64, stream: UnixStream, sender: Sender<Incoming>) -> Result<()> {
    stream.set_write_timeout(Some(Duration::from_millis(80)))?;
    sender.send(Incoming::New(id, stream.try_clone()?))?;
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        let count = reader.by_ref().take(MAX_REQUEST).read_line(&mut line)?;
        if count == 0 || count >= MAX_REQUEST as usize {
            return Ok(());
        }
        sender.send(Incoming::Line(id, line.trim().to_owned()))?;
    }
}
fn listen() -> Result<(Receiver<Incoming>, File)> {
    let path = socket()?;
    let lock = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    lock.try_lock()
        .context("BEACN Control is already running")?;
    if path.exists() {
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    let (tx, rx) = bounded(128);
    thread::Builder::new()
        .name("socket".into())
        .spawn(move || {
            for (id, connection) in listener.incoming().enumerate() {
                let Ok(stream) = connection else { continue };
                let tx = tx.clone();
                thread::spawn(move || {
                    let _ = read_client(id as u64, stream, tx.clone());
                    let _ = tx.send(Incoming::Gone(id as u64));
                });
            }
        })?;
    Ok((rx, lock))
}

struct Hardware {
    audio: Sender<Update>,
    events: Sender<Event>,
    mix: Option<Mixer>,
    retry: Receiver<Instant>,
    failures: usize,
    audio_retry: Receiver<Instant>,
}

impl Hardware {
    fn connect_audio(&mut self, m: &mut Model) {
        self.audio_retry = never();
        if m.demo || m.driver.is_some() {
            return;
        }
        match Driver::spawn(self.audio.clone()) {
            Ok(driver) => m.driver = Some(driver),
            Err(e) => {
                m.graph.error = e.to_string();
                self.audio_retry = after(Duration::from_secs(5));
            }
        }
    }

    // Access and firmware initialization can lag behind the kernel's event.
    // Exhaust a small retry budget, then wait for hotplug or manual refresh.
    fn retry_usb(&mut self) {
        if let Some(&ms) = [400, 1500, 5000].get(self.failures) {
            self.retry = after(Duration::from_millis(ms));
            self.failures += 1;
        }
    }

    fn scan(&mut self, m: &mut Model, devices: usb::Devices) {
        self.retry = never();
        if devices.mic != m.mic.as_ref().and_then(Mic::location) {
            m.attach(None);
        }
        if devices.mic.is_none() {
            m.mic_error.clear();
        } else if m.mic.is_none() {
            match Mic::open() {
                Ok(mic) => {
                    m.attach(Some(mic));
                    m.mic_error.clear();
                }
                Err(err) => {
                    m.mic_error = format!("{err:#}");
                    self.retry_usb();
                }
            }
        }
        if devices.mix.is_none() {
            self.mix = None;
            m.mix_version.clear();
            m.mix_error.clear();
        } else if self.mix.is_none() {
            match Mixer::start(self.events.clone(), m.scene()) {
                Ok(mixer) => self.mix = Some(mixer),
                Err(err) => {
                    m.mix_error = err.to_string();
                    self.retry_usb();
                }
            }
        }
    }
}

enum Wake {
    Scan,
    ConnectAudio,
    Client(Incoming),
    Audio(Update),
    Hardware(Event),
}

// Signals must wake the blocking select even on a completely quiet desktop.
fn shutdown_signal() -> Result<Receiver<()>> {
    use signal_hook::{
        consts::{SIGHUP, SIGINT, SIGTERM},
        iterator::Signals,
    };
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP])?;
    let (tx, rx) = bounded(1);
    thread::Builder::new()
        .name("shutdown".into())
        .spawn(move || {
            if signals.forever().next().is_some() {
                let _ = tx.send(());
            }
        })?;
    Ok(rx)
}

pub fn serve(demo: bool) -> Result<()> {
    // Subscribe before enumeration so a plug during startup cannot be lost.
    let hotplug = if demo { never() } else { usb::watch()? };
    let initial = if demo {
        usb::Devices::default()
    } else {
        usb::Devices::detect()?
    };
    if !demo && !initial.connected() {
        return Ok(());
    }
    let stopping = shutdown_signal()?;
    let mut model = Model::new(demo)?;
    let (requests, _lock) = listen()?;
    let (audio, changes) = unbounded();
    let (events, knobs) = unbounded();
    let mut hardware = Hardware {
        audio,
        events,
        mix: None,
        retry: never(),
        failures: 0,
        audio_retry: never(),
    };
    let mut clients = HashMap::<u64, Client>::new();
    hardware.connect_audio(&mut model);
    if !demo {
        hardware.scan(&mut model, initial);
    }
    let mut scene = model.scene();
    let mut last_update = String::new();
    loop {
        let mut alert = None;
        let wake = select! {
            recv(stopping) -> _ => break,
            recv(hotplug) -> msg => {
                msg.context("USB event monitor stopped")?;
                hardware.failures = 0;
                hardware.retry = after(Duration::from_millis(200));
                continue;
            },
            recv(hardware.retry) -> _ => Wake::Scan,
            recv(hardware.audio_retry) -> _ => Wake::ConnectAudio,
            recv(requests) -> msg => Wake::Client(msg?),
            recv(changes) -> msg => Wake::Audio(msg?),
            recv(knobs) -> msg => Wake::Hardware(msg?),
        };
        match wake {
            Wake::Scan => {
                let devices = usb::Devices::detect()?;
                if !devices.connected() {
                    for client in clients.values_mut().filter(|c| c.watch) {
                        client.send(r#"{"event":"unplugged"}"#);
                    }
                    break;
                }
                hardware.scan(&mut model, devices);
            }
            Wake::ConnectAudio => hardware.connect_audio(&mut model),
            Wake::Client(Incoming::New(id, stream)) => {
                clients.insert(
                    id,
                    Client {
                        stream,
                        watch: false,
                    },
                );
                continue;
            }
            Wake::Client(Incoming::Gone(id)) => {
                clients.remove(&id);
                continue;
            }
            Wake::Client(Incoming::Line(id, line)) => {
                let Some(client) = clients.get_mut(&id) else {
                    continue;
                };
                if line == "watch" {
                    client.watch = true;
                    if !client.send(&model.snapshot().to_string()) {
                        clients.remove(&id);
                    }
                    continue;
                }
                let result = parse(&line).and_then(|cmd| {
                    if !demo && matches!(cmd, Command::Refresh) {
                        hardware.failures = 0;
                        hardware.connect_audio(&mut model);
                        let devices = usb::Devices::detect()?;
                        if devices.connected() {
                            hardware.scan(&mut model, devices);
                        } else {
                            hardware.retry = after(Duration::ZERO);
                        }
                    }
                    model.apply(cmd)
                });
                if !client.watch || result.is_err() {
                    let ok = client.send(&reply(result, &model).to_string());
                    if !ok {
                        clients.remove(&id);
                    }
                } else {
                    last_update.clear();
                }
            }
            Wake::Audio(first) => {
                for update in std::iter::once(first).chain(changes.try_iter()) {
                    match update {
                        Update::Offline(_) => model.driver = None,
                        Update::Rejected => {
                            alert = Some("Audio server rejected the change".to_string());
                            model.driver = None;
                            model
                                .graph
                                .apply(Update::Offline("Reconnecting to audio server".into()));
                            continue;
                        }
                        _ => {}
                    }
                    model.graph.apply(update);
                }
                if model.driver.is_none() {
                    hardware.audio_retry = after(Duration::from_secs(3));
                }
            }
            Wake::Hardware(event) => {
                if matches!(event, Event::Offline(_)) {
                    hardware.mix = None;
                    hardware.retry_usb();
                } else if matches!(event, Event::Online(_)) && model.mic_error.is_empty() {
                    hardware.failures = 0;
                }
                if let Err(err) = model.physical(event) {
                    alert = Some(err.to_string());
                }
            }
        }
        if let Some(mix) = &hardware.mix {
            let next = model.scene();
            if next != scene {
                mix.show(next.clone());
                scene = next;
            }
        }
        if clients.values().any(|c| c.watch) {
            let mut data = model.snapshot();
            if let Some(error) = alert {
                data["error"] = json!(error);
            }
            let msg = data.to_string();
            if msg != last_update {
                clients.retain(|_, c| !c.watch || c.send(&msg));
                last_update = msg;
            }
        }
    }
    // The mixer owns USB until it has finished sending its last column.
    drop(hardware);
    let _ = fs::remove_file(socket()?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_in_ascii_reads_the_same() {
        let value = json!({"label": "B\u{fc}ro \u{1f600} \"\\"});
        let line = value.to_string();
        let plain = ascii(&line);
        assert!(!line.is_ascii() && plain.is_ascii());
        assert_eq!(plain, r#"{"label":"B\u00fcro \ud83d\ude00 \"\\"}"#);
        assert_eq!(serde_json::from_str::<Value>(&plain).unwrap(), value);
        assert!(matches!(ascii("{}"), Cow::Borrowed(_)));
    }
}
