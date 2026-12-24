#!/bin/bash
# Runs the real app and checks what it does.
# Usage: ci/test-mac.sh path/to/Pinpoint.app folder-for-pictures
set -uo pipefail
app=$1/Contents/MacOS/pinpoint; out=$2; mkdir -p "$out"
cfg="$HOME/Library/Application Support/Pinpoint/config.toml"
failed=0
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1   [$2]"; failed=1; fi; }
# The overlay as the window server sees it: "x y width height level".
cat > /tmp/windows.swift <<'SWIFT'
import CoreGraphics
import Foundation
let pid = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for w in all where (w[kCGWindowOwnerPID as String] as! Int) == pid {
  let b = w[kCGWindowBounds as String] as! [String: Double]
  let level = w[kCGWindowLayer as String] as! Int
  if level == 1000 { print(b["X"]! + b["Width"]! / 2, b["Y"]! + b["Height"]! / 2, b["Width"]!, level) }
}
let m = CGDisplayBounds(CGMainDisplayID())
FileHandle.standardError.write("screen \(m.midX) \(m.midY)\n".data(using: .utf8)!)
SWIFT
swiftc -o /tmp/windows /tmp/windows.swift || exit 1

"$app" --background & pid=$!
sleep 3
check "it keeps running" "kill -0 $pid"
check "a settings file was made" "[ -f '$cfg' ]"
where=$(/tmp/windows $pid 2>/tmp/screen); echo "      overlay: $where   $(cat /tmp/screen)"
check "the crosshair is exactly in the middle, above everything" "[ \"$(echo "$where" | cut -d' ' -f1,2)\" = \"$(cut -d' ' -f2,3 /tmp/screen)\" ]"
screencapture -x "$out/1-desktop.png" || echo "      (no picture possible here)"
"$app" --toggle; sleep 1
check "pinpoint --toggle hides it" "[ -z \"\$(/tmp/windows $pid 2>/dev/null)\" ]"
"$app" --toggle; sleep 1
check "and shows it again" "[ -n \"\$(/tmp/windows $pid 2>/dev/null)\" ]"
"$app" --next; sleep 1
check "pinpoint --next" "grep -q '^active = 1' '$cfg'"
"$app" --move; sleep 1; screencapture -x "$out/2-moving.png"; "$app" --move; sleep 1
check "moving and putting it down changes nothing by itself" "! grep -E '^offset_[xy] = ' '$cfg' | grep -qv '= 0$'"
cpu() { ps -o time= -p $pid | tr -d ' '; }
# See-through is on by default and looks at a button; without it nothing runs.
"$app" --quit; sleep 2; sed -i '' 's/^fade = .*/fade = false/' "$cfg"
"$app" --background & pid=$!
sleep 6; a=$(cpu); sleep 20; b=$(cpu)
used=$(echo "$a $b" | awk '{split($1,x,":"); split($2,y,":"); printf "%d", (y[1]*60+y[2]-x[1]*60-x[2])*100+0.5}')
check "no CPU while idle ($used hundredths of a second in 20 s)" "[ $used -le 2 ]"
echo "      memory: $(($(ps -o rss= -p $pid) / 1024)) MB, $(footprint $pid 2>/dev/null | grep -m1 -i footprint)"
"$app" --settings --modal none --page explorer & ui=$!
sleep 6; screencapture -x "$out/3-explorer.png"
check "the window opens" "kill -0 $ui"; kill $ui; sleep 1
"$app" --settings --modal none --page editor & ui=$!
sleep 5; screencapture -x "$out/4-editor.png"; kill $ui
"$app" --quit; sleep 2
check "pinpoint --quit" "! kill -0 $pid 2>/dev/null"

# Real key presses. Sending them can need a permission that a build server may
# not have, so these are only reported.
cat > /tmp/press.swift <<'SWIFT'
import CoreGraphics
import Foundation
let key = CGKeyCode(CommandLine.arguments[1])!
for down in [true, false] {
  CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)?.post(tap: .cghidEventTap)
  usleep(150000)
}
SWIFT
swiftc -o /tmp/press /tmp/press.swift || exit 1
sed -i '' '/^loadouts = /d; s/^active = .*/active = 0/' "$cfg"
cat >> "$cfg" <<TOML

[[loadouts]]
name = "Test"
everywhere = true
[[loadouts.slots]]
crosshair = 1
key = { ctrl = false, alt = false, shift = false, key = "1" }
[[loadouts.slots]]
crosshair = 3
key = { ctrl = false, alt = false, shift = false, key = "2" }
TOML
"$app" --background & pid=$!
sleep 3
width() { /tmp/windows $pid 2>/dev/null | cut -d' ' -f3; }
one=$(width); /tmp/press 19; sleep 1; two=$(width); /tmp/press 18; sleep 1; back=$(width)
echo "info  loadout buttons: width $one, after 2: $two, after 1: $back"
a=$(cpu); sleep 20; b=$(cpu)
used=$(echo "$a $b" | awk '{split($1,x,":"); split($2,y,":"); printf "%d", (y[1]*60+y[2]-x[1]*60-x[2])*100+0.5}')
check "hardly any CPU while looking at buttons ($used hundredths of a second in 20 s)" "[ $used -le 60 ]"
check "it still runs" "kill -0 $pid"
"$app" --settings --modal none --page loadouts & ui=$!
sleep 5; screencapture -x "$out/5-loadouts.png"; kill $ui
"$app" --quit
exit $failed
