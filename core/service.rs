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
use crossbeam_channel::{Receiver, Sender, bounded, select, tick, unbounded};
use serde_json::{Value, json};
use std::{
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
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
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
pub fn demo() -> Result<()> {
    let mut model = Model::new(true)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", model.snapshot())?;
    for request in io::stdin().lock().lines() {
        let line = request?;
        if line == "close" {
            break;
        }
        let result = parse(&line).and_then(|cmd| model.apply(cmd));
        writeln!(out, "{}", reply(result, &model))?;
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
    retry: Instant,
}

impl Hardware {
    fn scan(&mut self, m: &mut Model, force: bool) {
        if m.demo {
            return;
        }
        if m.driver.is_none() {
            match Driver::spawn(self.audio.clone()) {
                Ok(driver) => m.driver = Some(driver),
                Err(e) => m.graph.error = e.to_string(),
            }
        }
        let found = usb::Model::Mic.location();
        if found != m.mic.as_ref().and_then(Mic::location) {
            m.attach(None);
        }
        if found.is_none() {
            m.mic_error.clear();
        }
        let ready = force || Instant::now() >= self.retry;
        if found.is_some() && m.mic.is_none() && ready {
            match Mic::open() {
                Ok(mic) => {
                    m.attach(Some(mic));
                    m.mic_error.clear();
                }
                Err(err) => {
                    m.mic_error = format!("{err:#}");
                    self.retry = Instant::now() + Duration::from_secs(5);
                }
            }
        }
        if self.mix.is_none() {
            if usb::Model::Mix.location().is_none() {
                m.mix_error.clear();
            } else if ready {
                match Mixer::start(self.events.clone(), m.scene()) {
                    Ok(mixer) => self.mix = Some(mixer),
                    Err(err) => {
                        m.mix_error = err.to_string();
                        self.retry = Instant::now() + Duration::from_secs(5);
                    }
                }
            }
        }
    }
}

enum Wake {
    Scan,
    Client(Incoming),
    Audio(Update),
    Hardware(Event),
}

pub fn serve(demo: bool) -> Result<()> {
    let mut model = Model::new(demo)?;
    let (requests, _lock) = listen()?;
    let stopping = Arc::new(AtomicBool::new(false));
    for signal in [
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGHUP,
    ] {
        signal_hook::flag::register(signal, stopping.clone())?;
    }
    let (audio, changes) = unbounded();
    let (events, knobs) = unbounded();
    let mut hardware = Hardware {
        audio,
        events,
        mix: None,
        retry: Instant::now(),
    };
    let mut clients = HashMap::<u64, Client>::new();
    let mut scene = model.scene();
    hardware.scan(&mut model, true);
    let heartbeat = tick(Duration::from_secs(1));
    let mut last_update = String::new();
    while !stopping.load(Ordering::Relaxed) {
        let mut alert = None;
        let wake = select! {
            recv(heartbeat) -> _ => Wake::Scan,
            recv(requests) -> msg => Wake::Client(msg?),
            recv(changes) -> msg => Wake::Audio(msg?),
            recv(knobs) -> msg => Wake::Hardware(msg?),
        };
        match wake {
            Wake::Scan => {
                let location = model.mic.as_ref().and_then(Mic::location);
                let errors = (
                    model.mix_error.clone(),
                    model.mic_error.clone(),
                    model.graph.error.clone(),
                );
                hardware.scan(&mut model, false);
                if location == model.mic.as_ref().and_then(Mic::location)
                    && errors.0 == model.mix_error
                    && errors.1 == model.mic_error
                    && errors.2 == model.graph.error
                {
                    continue;
                }
            }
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
                    if matches!(cmd, Command::Refresh) {
                        hardware.scan(&mut model, true);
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
            }
            Wake::Hardware(event) => {
                if matches!(event, Event::Offline(_)) {
                    hardware.mix = None;
                    hardware.retry = Instant::now() + Duration::from_secs(3);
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
