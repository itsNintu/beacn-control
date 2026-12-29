#!/usr/bin/env python3
"""Exercise real client processes against a hardware-free, isolated service."""
import json
import os
from pathlib import Path
import socket
import stat
import subprocess
import sys
import tempfile
import time

build = Path(sys.argv[1]).resolve()
ctl = build / "beacnctl"


def command(*args, ok=True):
    proc = subprocess.run([ctl, *args], text=True, capture_output=True, timeout=6)
    assert (proc.returncode == 0) == ok, (args, proc.stderr)
    return json.loads(proc.stdout) if proc.stdout else {}


def send(op, *, ok=True, **args):
    return command("send", json.dumps({"op": op, **args}), ok=ok)


def check(root):
    path = root / "beacn-control.sock"
    for _ in range(120):
        if path.is_socket():
            break
        time.sleep(0.025)
    assert path.is_socket()
    assert stat.S_IMODE(path.stat().st_mode) == 0o600
    assert command("status")["demo"]
    command("serve", "--demo", ok=False)
    assert command("status")["demo"]

    # An otherwise idle service used to stall QProcess when stdout was
    # passed through a blocking splice. A real, non-demo window exercises
    # exactly that path while the service is still entirely simulated.
    shot = root / "window.png"
    qt = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
              QT_FORCE_STDERR_LOGGING="1", OMARCHY_LOOK_SCREENSHOT=str(shot),
              OMARCHY_LOOK_SIZE="410x690", OMARCHY_LOOK_DELAY_MS="120",
              OMARCHY_LOOK_KEYS="E")
    proc = subprocess.run([build / "beacn", "--window"], env=qt, capture_output=True,
                          text=True, timeout=6, check=True)
    assert shot.stat().st_size > 10000, proc.stderr
    assert "qrc:" not in proc.stderr, proc.stderr

    initial = command("status")
    assert initial["settings"]["layout"] == "faders"
    for layout in ["dials", "bigType", "focus", "hybrid", "faders"]:
        changed = send("layout", value=layout)
        assert changed["settings"] == dict(initial["settings"], layout=layout)
        assert changed["knobs"] == initial["knobs"]
        assert changed["values"] == initial["values"]
        preview = root / (layout + ".jpg")
        command("preview", preview, layout)
        assert preview.read_bytes().startswith(b"\xff\xd8")
    command("send", '{"op":"layout","value":"unknown"}', ok=False)
    assert command("status")["settings"] == initial["settings"]

    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sub:
        sub.settimeout(3)
        sub.connect(str(path))
        sub.sendall(b"watch\n")
        with sub.makefile() as lines:
            initial = json.loads(lines.readline())
            assert initial["knobs"][2]["live"]
            send("bind", knob=2, targets=["app:discord", "app:spotify"])
            assert json.loads(lines.readline())["knobs"][2]["title"] == "2 apps"
            send("level", knob=2, value=32)
            assert json.loads(lines.readline())["knobs"][2]["level"] == 32
            send("mute", knob=2)
            assert json.loads(lines.readline())["knobs"][2]["muted"]
            send("mic", id="gain", value=13)
            assert json.loads(lines.readline())["values"]["gain"] == 13
            assert "error" in send("mic", id="gain", value=21, ok=False)
            assert "error" in send("mic", id="usb", value=0, ok=False)
            assert "error" in send("level", knob=0, value=101, ok=False)
            assert "error" in send("rename", knob=0, name="x" * 25, ok=False)
            assert command("status")["values"]["gain"] == 13
            command("send", '{"op":"bad"}', ok=False)
    # Two views that both ask for silence get it, not a toggle each.
    for muted in [True, True, False, False]:
        assert send("mute", knob=2, muted=muted)["knobs"][2]["muted"] == muted
        choices = send("sourceMute", key="beacn-mic", muted=muted)["choices"]
        assert [c["muted"] for c in choices if c["key"] == "beacn-mic"] == [muted]
    send("mute", knob=2, muted="yes", ok=False)
    assert not (root / "beacn/mix.json").exists()


with tempfile.TemporaryDirectory(prefix="beacn-test-") as tmp:
    root = Path(tmp)
    os.environ.update(XDG_RUNTIME_DIR=tmp, XDG_CONFIG_HOME=tmp, HOME=tmp)
    svc = subprocess.Popen([ctl, "serve", "--demo"])
    try:
        check(root)
    finally:
        svc.terminate()
        svc.wait(timeout=5)
    assert svc.returncode == 0
    assert not (root / "beacn-control.sock").exists()

    # Start a window before the service. It should reconnect on socket
    # creation and close on a confirmed last unplug.
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
        qt = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software")
        window = subprocess.Popen([build / "beacn", "--window"], env=qt)
        try:
            time.sleep(0.5)
            assert window.poll() is None
            listener.bind(str(root / "beacn-control.sock"))
            listener.listen()
            listener.settimeout(5)
            with listener.accept()[0] as client:
                client.settimeout(3)
                assert client.makefile("rb").readline() == b"watch\n"
                client.sendall(b'{"event":"unplugged"}\n')
            assert window.wait(timeout=4) == 0
        finally:
            if window.poll() is None:
                window.kill()
                window.wait()
