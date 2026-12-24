#!/bin/bash
# Runs the real program on a virtual screen and checks what it does.
# Usage: ci/test-linux.sh path/to/pinpoint folder-for-pictures
set -uo pipefail
app=$(realpath "$1"); out=$(realpath -m "$2"); mkdir -p "$out"
export HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d) DISPLAY=:9
unset XDG_CONFIG_HOME XDG_DATA_HOME WAYLAND_DISPLAY
chmod 700 "$XDG_RUNTIME_DIR"
cfg=$HOME/.config/pinpoint/config.toml
failed=0
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1   [$2]"; failed=1; fi; }
shot() { import -window root "$out/$1.png"; }
# Colored (not gray) pixels around the middle of the screen.
count() { convert "$1" -gravity center -crop 80x80+0+0 +repage -colorspace HSL -channel G -separate -threshold 60% -format '%[fx:int(mean*w*h+0.5)]' info:; }
colored() { import -window root /tmp/now.png; count /tmp/now.png; }

Xvfb :9 -screen 0 1280x720x24 +extension Composite +extension RANDR >/dev/null 2>&1 &
sleep 2
eval "$(dbus-launch --sh-syntax)"
openbox >/dev/null 2>&1 &
sleep 1
xsetroot -solid '#808080'

mkdir -p "$(dirname "$cfg")"
"$app" --background & pid=$!
sleep 2
check "it keeps running" "kill -0 $pid"
check "a settings file was made" "[ -f '$cfg' ]"
n=$(colored); shot 1-desktop
check "the crosshair is visible ($n pixels)" "[ ${n:-0} -gt 10 ]"
win=$(xdotool search --name 'Pinpoint overlay' | head -1)
eval "$(xdotool getwindowgeometry --shell "$win")"
check "it is exactly in the middle ($X,$Y $WIDTH x $HEIGHT)" "[ $((X + WIDTH / 2)) = 640 ] && [ $((Y + HEIGHT / 2)) = 360 ]"
under=$(xdotool mousemove 640 355 getmouselocation --shell | sed -n 's/WINDOW=//p')
check "clicks go through it" "[ '$under' != '$win' ]"

xdotool key ctrl+alt+1; sleep 0.5; n=$(colored)
check "Ctrl+Alt+1 hides it" "[ $n = 0 ]"
xdotool key ctrl+alt+1; sleep 0.5; n=$(colored)
check "and shows it again" "[ $n -gt 10 ]"
"$app" --toggle; sleep 0.5; n=$(colored)
check "pinpoint --toggle hides it" "[ $n = 0 ]"
"$app" --toggle; "$app" --next; sleep 0.5
check "pinpoint --next" "grep -q '^active = 1' '$cfg'"
xdotool key ctrl+alt+2; sleep 0.5
check "Ctrl+Alt+2" "grep -q '^active = 2' '$cfg'"

"$app" --move; sleep 0.5; shot 2-moving
xdotool key Right Right Right shift+Down; sleep 0.3; xdotool key Return; sleep 0.5
check "moving with the arrow keys" "grep -q '^offset_x = 3' '$cfg' && grep -q '^offset_y = 10' '$cfg'"
"$app" --move; sleep 0.5
xdotool mousemove 650 375 mousedown 1 mousemove 660 380 mousemove 750 400 mouseup 1; sleep 0.3
xdotool key Return; sleep 0.5
check "moving with the mouse" "grep -q '^offset_x = 103' '$cfg' && grep -q '^offset_y = 35' '$cfg'"
"$app" --move; sleep 0.3; xdotool key Left Left; xdotool key Escape; sleep 0.5
check "Esc cancels" "grep -q '^offset_x = 103' '$cfg'"
sed -i 's/^offset_x = .*/offset_x = 0/; s/^offset_y = .*/offset_y = 0/; s/^active = .*/active = 0/' "$cfg"
"$app" --quit; sleep 0.5
check "pinpoint --quit" "! kill -0 $pid 2>/dev/null"

"$app" --background & pid=$!
sleep 1.5
xterm -fullscreen -bg '#404040' & game=$!
sleep 2; n=$(colored); shot 3-fullscreen
check "it stays above a fullscreen program ($n)" "[ $n -gt 10 ]"
# See-through is on by default and looks at a button; without it nothing runs.
sed -i 's/^fade = .*/fade = false/; 0,/^games = .*/s//games = ["xterm"]/; s/^hide_outside_games = .*/hide_outside_games = true/' "$cfg"
"$app" --quit; sleep 0.5; "$app" --background & sleep 1.5; pid=$(pgrep -f -- '--background' | head -1)
ticks() { awk '{print $14 + $15}' "/proc/$pid/stat"; }
a=$(ticks); sleep 5; b=$(ticks)
check "no CPU while idle ($((b - a)) ticks in 5 s)" "[ $((b - a)) -le 1 ]"
n=$(colored); check "only in my games: shown in the game" "[ $n -gt 10 ]"
kill $game; sleep 1; n=$(colored)
check "only in my games: hidden outside it" "[ $n = 0 ]"
xmessage -center -geometry +10+10 hello & other=$!
sleep 1
check "only in my games: hidden in another program" "xwininfo -id \$(xdotool search --name 'Pinpoint overlay' | head -1) | grep -q IsUnMapped"
kill $other
sed -i 's/^hide_outside_games = .*/hide_outside_games = false/; s/^games = \["xterm"\]/games = []/; s/^welcome_done = .*/welcome_done = true/; s/^shortcuts_asked = .*/shortcuts_asked = true/' "$cfg"
"$app" --quit; sleep 0.5

# A loadout with two buttons, and a crosshair that disappears while aiming.
sed -i 's/^active = .*/active = 0/; 0,/^fade = .*/s//fade = true/; 0,/^fade_to = .*/s//fade_to = 0.0/; /^loadouts = /d' "$cfg"
cat >> "$cfg" <<TOML

[[loadouts]]
name = "Fortnite"
everywhere = true
games = ["FortniteClient-Win64-Shipping.exe"]
[[loadouts.slots]]
crosshair = 1
key = { ctrl = false, alt = false, shift = false, key = "1" }
[[loadouts.slots]]
crosshair = 2
key = { ctrl = false, alt = false, shift = false, key = "2" }
[[loadouts.slots]]
crosshair = 4
key = { ctrl = false, alt = false, shift = false, key = "Mouse4" }

[[profiles]]
name = "Snowflake"
cross = false
custom = true
[[profiles.layers]]
name = "Arm"
path = "6,0 18,0"
width = 3.0
cap = "round"
color = [190, 90, 255, 255]
repeat = 10
[[profiles.layers]]
name = "Dot"
path = "z-2,-2 2,-2 2,2 -2,2"
style = "fill"
radius = 2.0
color = [255, 230, 60, 255]
TOML
# As long as a quick finger. xdotool lets go within a millisecond.
tap() { xdotool keydown "$1"; sleep 0.06; xdotool keyup "$1"; sleep 0.3; }
buttons() {
  xdotool mousemove 5 700
  a=$(colored); tap 2; b=$(colored)
  check "$1: 2 shows another crosshair ($a, $b pixels)" "[ $a -gt 10 ] && [ $b -gt 3 ] && [ $a != $b ]"
  xdotool mousedown 8; sleep 0.06; xdotool mouseup 8; sleep 0.3; n=$(colored)
  check "$1: so does a side button of the mouse ($n)" "[ $n -gt 10 ] && [ $n != $b ]"
  xdotool keydown shift; tap 1; xdotool keyup shift; n=$(colored)
  check "$1: 1 goes back, also with Shift down ($n)" "[ $n = $a ]"
  xdotool mousedown 3; sleep 0.3; n=$(colored); xdotool mouseup 3
  check "$1: the right mouse button hides it ($n)" "[ $n = 0 ]"
  sleep 0.3; n=$(colored); xdotool key Escape
  check "$1: and letting go shows it ($n)" "[ $n = $a ]"
}
"$app" --background & sleep 1.5
buttons "without a compositor"
"$app" --quit; sleep 0.5

picom --backend xrender >/dev/null 2>&1 &
sleep 1
"$app" --background & pid=$!
sleep 2; n=$(colored); shot 4-compositor
check "with a compositor ($n)" "[ $n -gt 10 ]"
check "the tray icon is there" "dbus-send --session --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.ListNames | grep -q StatusNotifierItem"
a=$(ticks); sleep 5; b=$(ticks)
check "hardly any CPU while looking at buttons ($((b - a)) ticks in 5 s)" "[ $((b - a)) -le 10 ]"
buttons "with a compositor"
echo "      memory: $(awk '/VmRSS|RssAnon/ {printf "%s %s kB  ", $1, $2}' "/proc/$pid/status")"

"$app" --settings --modal none --page explorer & ui=$!
sleep 5; shot 5-explorer
check "the window opens" "kill -0 $ui && xdotool search --name '^Pinpoint$' >/dev/null"
"$app" --settings; check "a second window is not opened" "[ $(pgrep -fc -- '--settings') = 1 ]"
kill $ui; sleep 0.5
"$app" --settings --modal none --page editor & ui=$!
sleep 4; shot 6-editor; kill $ui; sleep 0.5
"$app" --settings --modal none --page settings & ui=$!
sleep 4; shot 7-settings; kill $ui; sleep 0.5
"$app" --settings --modal none --page loadouts & ui=$!
sleep 4; shot 11-loadouts; kill $ui; sleep 0.5
"$app" --settings --modal none --tab color & ui=$!
sleep 4; shot 12-color; kill $ui; sleep 0.5
"$app" --settings --modal none --page loadouts --loadout 0 & ui=$!
sleep 4; shot 14-loadout; kill $ui; sleep 0.5
"$app" --settings --modal none --sel 99 & ui=$!
sleep 4; shot 15-shape; kill $ui; sleep 0.5
"$app" --settings --modal none --sel 99 --part 2 --tab color & ui=$!
sleep 4; shot 16-part-color; kill $ui; sleep 0.5
"$app" --settings --modal none --sel 99 --page editor --layer 0 & ui=$!
sleep 4; shot 17-editor-part; kill $ui; sleep 0.5
"$app" --settings & ui=$!
sleep 4; shot 13-news; kill $ui; sleep 0.5
"$app" --quit; sleep 0.5
check "everything is closed" "! pgrep -x pinpoint >/dev/null"

# Wayland, with XWayland for the overlay.
if command -v sway >/dev/null; then
  unset DISPLAY
  printf 'output * resolution 1280x720 bg #808080 solid_color\nxwayland enable\n' > "$HOME/sway"
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c "$HOME/sway" >"$out/sway.log" 2>&1 & sway=$!
  sleep 3
  export WAYLAND_DISPLAY=$(basename "$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -name 'wayland-*' ! -name '*.lock' | head -1)")
  export SWAYSOCK=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -name 'sway-ipc*' | head -1)
  export DISPLAY=$(basename "$(ls -t /tmp/.X11-unix | grep -v '^X9$' | head -1)" | tr X :)
  middle() { grim "$out/$1.png"; count "$out/$1.png"; }
  "$app" --background & pid=$!
  sleep 3; n=$(middle 8-wayland)
  check "on Wayland ($n, display $DISPLAY)" "[ ${n:-0} -gt 10 ]"
  foot --fullscreen -o colors.background=404040 >/dev/null 2>&1 & game=$!
  sleep 2; n=$(middle 9-wayland-fullscreen)
  check "on Wayland, above a fullscreen program ($n)" "[ ${n:-0} -gt 10 ]"
  kill $game
  "$app" --settings --modal none & ui=$!
  sleep 4; grim "$out/10-wayland-window.png"
  check "the window opens on Wayland" "kill -0 $ui"
  kill $ui; "$app" --quit; kill $sway
fi
exit $failed
