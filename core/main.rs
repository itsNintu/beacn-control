mod audio;
mod display;
mod mic;
mod mix;
mod model;
mod service;
mod settings;
mod usb;

use anyhow::{Context, Result, bail};
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    thread,
    time::Duration,
};

const LINE: u64 = 1024 * 1024;

fn connect() -> Result<UnixStream> {
    UnixStream::connect(service::socket()?)
        .context("BEACN service unavailable. Start beacn.service or run beacnctl serve")
}

fn watch() -> Result<()> {
    let mut stream = connect()?;
    writeln!(stream, "watch")?;
    let mut tx = stream.try_clone()?;
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if line == "close" || writeln!(tx, "{line}").is_err() {
                break;
            }
        }
        let _ = tx.shutdown(Shutdown::Both);
    });
    // Explicit line writes let Qt drain its pipe while the socket waits
    // for the next hardware event. A blocking splice can hold the pipe.
    let mut out = io::stdout().lock();
    let mut reader = BufReader::new(stream);
    while let Some(line) = answer(&mut reader)? {
        writeln!(out, "{}", service::ascii(&line))?;
        out.flush()?;
    }
    Ok(())
}
// One line from the service, or None once it has gone. A state takes a few
// kilobytes.
fn answer(reader: &mut impl BufRead) -> Result<Option<String>> {
    let mut line = String::new();
    reader.take(LINE).read_line(&mut line)?;
    if line.len() as u64 == LINE {
        bail!("The BEACN service sent a line without an end");
    }
    Ok((!line.is_empty()).then(|| line.trim_end_matches('\n').to_owned()))
}
fn query(request: &str) -> Result<()> {
    let _ = service::parse(request)?;
    let mut stream = connect()?;
    stream.set_read_timeout(Some(Duration::from_secs(6)))?;
    // A pretty-printed JSON argument is still one line on the wire.
    let value: serde_json::Value = serde_json::from_str(request)?;
    writeln!(stream, "{value}")?;
    let line = answer(&mut BufReader::new(stream))?.context("The BEACN service did not answer")?;
    let response: serde_json::Value = serde_json::from_str(&line)?;
    println!("{response}");
    if let Some(error) = response.get("error") {
        bail!("{error}")
    }
    Ok(())
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    match args.as_slice() {
        ["connected"] => {
            if !usb::Devices::detect()?.connected() {
                std::process::exit(1);
            }
        }
        ["serve"] => service::serve(false)?,
        ["serve", "--demo"] => service::serve(true)?,
        ["demo"] => service::demo()?,
        ["watch"] => watch()?,
        ["status"] => query(r#"{"op":"status"}"#)?,
        ["send", json] => query(json)?,
        ["preview", path] | ["preview", path, _] => {
            let renderer = display::Display::new()?;
            let mut scene = model::Model::new(true)?.scene();
            if let Some(name) = args.get(2) {
                scene.layout = serde_json::from_value(serde_json::json!(name))
                    .context("Choose faders, dials, bigType, focus or hybrid")?;
            }
            let view = scene.view(std::time::Instant::now());
            fs::write(path, renderer.preview(&scene.frame, view)?)?;
        }
        ["--version"] => println!("beacnctl {}", env!("CARGO_PKG_VERSION")),
        [] | ["--help"] => println!(
            "beacnctl connected | serve [--demo] | status | send JSON | watch | demo | preview FILE.jpg [faders|dials|bigType|focus|hybrid]"
        ),
        _ => bail!("Unknown command. See beacnctl --help"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_whole_lines_and_no_endless_one() {
        let mut service = &b"{}\n\nlast"[..];
        let mut next = || answer(&mut service).unwrap();
        assert_eq!(next().as_deref(), Some("{}"));
        assert_eq!(next().as_deref(), Some(""));
        assert_eq!(next().as_deref(), Some("last"));
        assert_eq!(next(), None);
        assert!(answer(&mut BufReader::new(io::repeat(b'x'))).is_err());
    }
}
