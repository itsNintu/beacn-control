use crate::{
    display::{Display, Frame, WIDTH},
    usb::{Link, Model},
};
use anyhow::{Result, ensure};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use std::{
    thread,
    time::{Duration, Instant},
};

const POLL: Duration = Duration::from_millis(30);
const KEEP_ALIVE: Duration = Duration::from_secs(1);
const LONG_PRESS: Duration = Duration::from_millis(550);

#[derive(Debug, PartialEq)]
pub enum Event {
    Online(String),
    Offline(String),
    Turn(usize, i8),
    Click(usize),
    SwitchOutput,
}

#[derive(Default)]
struct Knobs {
    since: [Option<Instant>; 4],
    held: [bool; 4],
    initialized: bool,
}

impl Knobs {
    fn accept(&mut self, report: &[u8], now: Instant, tx: &Sender<Event>) -> Result<bool> {
        ensure!(report.len() >= 10, "Short knob report");
        let mut activity = false;
        for i in 0..4 {
            let delta = report[4 + i] as i8;
            let down = report[8] & (1 << i) != 0;
            if !self.initialized {
                // Suppress stale movement and releases from before attachment.
                self.held[i] = down;
                continue;
            }
            if delta != 0 {
                let _ = tx.send(Event::Turn(i, delta));
                activity = true;
            }
            match (down, self.since[i]) {
                (true, None) if !self.held[i] => {
                    self.since[i] = Some(now);
                    activity = true;
                }
                (true, Some(t)) if !self.held[i] && now.duration_since(t) >= LONG_PRESS => {
                    self.held[i] = true;
                    let _ = tx.send(Event::SwitchOutput);
                    activity = true;
                }
                (false, t) => {
                    if let Some(start) = t
                        && !self.held[i]
                    {
                        let action = if now.duration_since(start) >= LONG_PRESS {
                            Event::SwitchOutput
                        } else {
                            Event::Click(i)
                        };
                        let _ = tx.send(action);
                        activity = true;
                    }
                    self.held[i] = false;
                    self.since[i] = None;
                }
                _ => {}
            }
        }
        self.initialized = true;
        Ok(activity)
    }
}

fn image_packets(jpeg: &[u8], index: usize) -> impl Iterator<Item = [u8; 1024]> + '_ {
    let mut end = [0u8; 1024];
    end[..4].copy_from_slice(&[255, 255, 255, 0x50]);
    end[4..8].copy_from_slice(&(jpeg.len() as u32 - 1).to_le_bytes());
    end[8..12].copy_from_slice(&((index * WIDTH) as u32).to_le_bytes());
    jpeg.chunks(1020)
        .enumerate()
        .map(|(seq, bytes)| {
            let mut packet = [0u8; 1024];
            packet[0..4].copy_from_slice(&(seq as u32 | 0x50000000).to_le_bytes());
            packet[4..4 + bytes.len()].copy_from_slice(bytes);
            packet
        })
        .chain(std::iter::once(end))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub frame: Frame,
    pub brightness: u8,
    pub dim_seconds: u16,
}

pub struct Mixer {
    updates: Option<Sender<Scene>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Mixer {
    pub fn start(events: Sender<Event>, first: Scene) -> Result<Self> {
        let (updates, rx) = unbounded();
        let worker = thread::Builder::new().name("mix".into()).spawn(move || {
            if let Err(error) = run(first, rx, &events) {
                let _ = events.send(Event::Offline(format!("{error:#}")));
            }
        })?;
        Ok(Self {
            updates: Some(updates),
            worker: Some(worker),
        })
    }
    pub fn show(&self, s: Scene) {
        if let Some(tx) = &self.updates {
            let _ = tx.send(s);
        }
    }
}
impl Drop for Mixer {
    fn drop(&mut self) {
        self.updates.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn run(scene: Scene, rx: Receiver<Scene>, events: &Sender<Event>) -> Result<()> {
    let display = Display::new()?;
    let mut link = Link::open(Model::Mix)?;
    link.send(&[0, 1, 0, 4, 0, 0, 0, 0])?;
    thread::sleep(Duration::from_millis(100));
    let result = drive(&mut link, display, scene, rx, events);
    // Hand control back to the device on stop, and on recoverable failures.
    let _ = link.send(&[0, 1, 0, 4, 1, 0, 0, 0]);
    result
}

fn drive(
    link: &mut Link,
    display: Display,
    mut scene: Scene,
    rx: Receiver<Scene>,
    events: &Sender<Event>,
) -> Result<()> {
    link.send(&[0, 0, 0, 0xf1])?;
    thread::sleep(Duration::from_millis(250));
    let polled = link.version > 0x12000050;
    let mut last_frame: [Option<crate::display::Strip>; 4] = std::array::from_fn(|_| None);
    let mut current_brightness = 0;
    let mut last_touch = Instant::now();
    let mut next_read = last_touch;
    let mut next_ping = last_touch + KEEP_ALIVE;
    let mut knobs = Knobs {
        initialized: !polled,
        ..Knobs::default()
    };
    let mut cursor = 0;
    let _ = events.send(Event::Online(link.firmware()));
    loop {
        let now = Instant::now();
        if now >= next_ping {
            link.send(&[0, 0, 0, 0xf1])?;
            next_ping = now + KEEP_ALIVE;
        }
        if now >= next_read {
            let mut buf = [0; 64];
            let count = if polled {
                link.send(&[0, 0, 0, 5])?;
                // The 1.2.0.83 Mix queues two more type-2 identity
                // replies before input starts. Never interpret them as turns.
                let mut received = 0;
                for _ in 0..4 {
                    let n = link.read(&mut buf, Duration::from_millis(500))?;
                    if n >= 10 && buf[3] == 6 {
                        received = n;
                        break;
                    }
                }
                ensure!(received > 0, "Missing Mix control report");
                received
            } else {
                match link.read(&mut buf, Duration::from_millis(5)) {
                    Ok(n) => n,
                    Err(rusb::Error::Timeout) => 0,
                    Err(err) => return Err(err.into()),
                }
            };
            if count > 0 && knobs.accept(&buf[..count], now, events)? {
                last_touch = now;
            }
            next_read = now + POLL;
        }
        let target = if scene.dim_seconds > 0
            && last_touch.elapsed() >= Duration::from_secs(scene.dim_seconds as u64)
        {
            1
        } else {
            scene.brightness.clamp(1, 100)
        };
        if current_brightness != target {
            link.send(&[0, 0, 0, 4, target, 0, 0, 0])?;
            current_brightness = target;
        }
        let dirty = (0..4)
            .map(|n| (n + cursor) % 4)
            .find(|&i| last_frame[i].as_ref() != Some(&scene.frame[i]));
        if let Some(i) = dirty {
            let jpeg = display.column(&scene.frame[i])?;
            // An image is one transaction. Never check for cancellation,
            // enqueue a different image or drop USB between these packets.
            for packet in image_packets(&jpeg, i) {
                link.send(&packet)?;
            }
            last_frame[i] = Some(scene.frame[i].clone());
            cursor = (i + 1) % 4;
            thread::sleep(Duration::from_millis(10));
        }
        let delay = if dirty.is_some() {
            Duration::ZERO
        } else {
            next_read.saturating_duration_since(Instant::now())
        };
        match rx.recv_timeout(delay) {
            Ok(latest) => {
                scene = rx.try_iter().last().unwrap_or(latest);
                last_touch = Instant::now();
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horizontal_column_uses_unpadded_length_and_offset() {
        for n in [1, 1020, 1021, 8177] {
            let jpg = vec![63; n];
            let data: Vec<_> = image_packets(&jpg, 3).collect();
            assert_eq!(data.len(), n.div_ceil(1020) + 1);
            let end = data.last().unwrap();
            assert_eq!(&end[0..4], &[255, 255, 255, 80]);
            assert_eq!(&end[4..8], &(n as u32 - 1).to_le_bytes());
            assert_eq!(&end[8..12], &600u32.to_le_bytes());
            assert_eq!(data[n.div_ceil(1020) - 1][4 + (n - 1) % 1020], 63);
        }
    }
    #[test]
    fn short_and_long_presses_are_exclusive() {
        let (tx, rx) = unbounded();
        let mut knobs = Knobs::default();
        let start = Instant::now();
        for (ms, buttons) in [(0, 0), (40, 3), (140, 1), (610, 1), (800, 1), (900, 0)] {
            let mut r = [0; 10];
            r[8] = buttons;
            if ms == 140 {
                r[6] = 253;
            }
            knobs
                .accept(&r, start + Duration::from_millis(ms), &tx)
                .unwrap();
        }
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            vec![Event::Click(1), Event::Turn(2, -3), Event::SwitchOutput]
        );
    }
    #[test]
    fn first_report_does_not_turn_or_unmute() {
        let (tx, rx) = unbounded();
        let mut knobs = Knobs::default();
        for state in [[255; 12], [0; 12]] {
            knobs.accept(&state, Instant::now(), &tx).unwrap();
        }
        assert!(rx.is_empty());
        assert!(knobs.accept(&[0; 8], Instant::now(), &tx).is_err());
    }
}
