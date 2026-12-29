#!/usr/bin/env bash
# Exercise the dropdown's pipe to beacnctl under the real Quickshell, with
# simulated devices and without loading the user's shell.
set -euo pipefail
panel=$1
core=$2
quickshell=$3
root=$(mktemp -d)
trap 'rm -r -- "$root"' EXIT
mkdir "$root/config" "$root/home"
cp "$panel/"{Session.qml,Lines.qml} "$root/config/"
cat > "$root/config/shell.qml" <<'QML'
import QtQuick
import Quickshell

ShellRoot {
    Session {
        id: backend
        demoMode: true
        property double asked: Date.now()
        property int answers: 0
        Component.onCompleted: begin()
        // Act on a state once it is in place.
        onStateChanged: if (state.knobs) Qt.callLater(advance)
        function advance() {
            console.log("SESSION answer", ++answers, state.knobs[0].level, state.choices[0].label)
            if (answers === 1 && Quickshell.env("EDIT")) send({op: "level", knob: 0, value: 32})
            // Close it and open it again before it has gone.
            else if (answers === 1 && Quickshell.env("REOPEN")) { end(); begin() }
            else if (answers === 2) end()
        }
        onFailedChanged: if (failed) console.log("SESSION failed", Date.now() - asked < 2500 ? "at once" : "in time")
    }
}
QML
printf 'close\n' | env -i HOME="$root/home" "$core" demo > "$root/state"
sed -i '1s/"label":"[^"]*"/"label":"B\\u00fcro \\ud83d\\ude00"/' "$root/state"

# session NAME LINE... : run the panel's client with the beacnctl on standard
# input, wait for each line in turn, then for the helper to have gone.
session() {
  local name=$1 shell log=$root/$1.log line
  shift
  mkdir -p "$root/$name.bin" "$root/$name.run"
  chmod 700 "$root/$name.run"
  { echo '#!/bin/bash'; cat; } > "$root/$name.bin/beacnctl"
  chmod +x "$root/$name.bin/beacnctl"
  : > "$log"
  env -i HOME="$root/home" XDG_RUNTIME_DIR="$root/$name.run" PATH="$root/$name.bin" \
    CORE="$(realpath "$core")" STATE="$root/state" EDIT="${EDIT-}" REOPEN="${REOPEN-}" \
    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software "$quickshell" -p "$root/config" --no-color > "$log" 2>&1 &
  shell=$!
  for line in "$@" gone; do
    for attempt in {1..400}; do
      if [[ $line == gone ]]; then pgrep -P "$shell" > /dev/null || continue 2
      elif grep -q "SESSION $line\$" "$log"; then continue 2; fi
      sleep .04
    done
    echo "$name: no '$line'" >&2
    cat "$log" >&2
    pkill -KILL -P "$shell" || true
    kill -KILL "$shell"
    return 1
  done
  kill "$shell"
  wait "$shell" 2>/dev/null || true
}
# The real one with simulated devices.
EDIT=1 session real 'answer 1 46 Chromium' 'answer 2 32 Chromium' <<'SH' &
exec "$CORE" "$@"
SH
real=$!
# A broken one must not fill the shell's memory, keep the dropdown waiting or
# stay behind. First, a line without an end.
session flood 'failed at once' <<'SH' &
exec /usr/bin/tr '\0' x < /dev/zero
SH
flood=$!
# A state in pieces, then half of another.
session stall 'answer 1 46 Büro 😀' 'failed in time' <<'SH' &
state=$(< "$STATE")
for ((at = 0; at < ${#state}; at += 97)); do printf %s "${state:at:97}"; done
printf '\n{"knobs":'
exec /usr/bin/sleep 60
SH
stall=$!
# Deaf to "close" and to being told to stop. The second one is no better.
REOPEN=1 session deaf 'answer 1 46 Büro 😀' 'answer 2 46 Büro 😀' <<'SH' &
trap '' TERM
/usr/bin/cat "$STATE"
exec /usr/bin/sleep 60
SH
deaf=$!
status=0
for case in "$real" "$flood" "$stall" "$deaf"; do wait "$case" || status=1; done
exit $status
