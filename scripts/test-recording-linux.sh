#!/usr/bin/env bash
# Start from the checkout root. This test never targets the user's X server.
set -euo pipefail
if [[ ${1:-} != inside ]]; then
  export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
  export PATH="$CARGO_HOME/bin:$PATH"
  unset WAYLAND_DISPLAY WAYLAND_SOCKET DISPLAY DBUS_SESSION_BUS_ADDRESS
  # Keep the same X server when the last client exits between Firefox and Thunar.
  exec xvfb-run --auto-servernum --server-num=170 -s '-screen 0 1024x768x24 -noreset -nolisten tcp' \
    dbus-run-session -- bash "$0" inside
fi
[[ $DISPLAY =~ ^:[1-9][0-9]{2,3}$ && -f $XAUTHORITY ]]
export SNAPPERDROP_XVFB=isolated XDG_SESSION_TYPE=x11 GDK_BACKEND=x11 NO_AT_BRIDGE=1
unset WAYLAND_DISPLAY WAYLAND_SOCKET
work=$(mktemp -d /tmp/snapper-recording.XXXXXXXX)
echo "Synthetic evidence directory: $work"
export HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data"
export XDG_CACHE_HOME="$work/cache" XDG_RUNTIME_DIR="$work/run"
export SNAPPERDROP_VIDEO_SAMPLE="$work/samples"
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_RUNTIME_DIR" "$SNAPPERDROP_VIDEO_SAMPLE"
chmod 700 "$XDG_RUNTIME_DIR"
export SNAPPERDROP_FFMPEG=${SNAPPERDROP_FFMPEG:-$(command -v ffmpeg)}
cargo test --locked --lib isolated_x11_video_pointer -- --ignored --test-threads=1
export SNAPPERDROP_DROP_RECEIVER=ready
movie="$SNAPPERDROP_VIDEO_SAMPLE/area.mp4"
if [[ -v SNAPPERDROP_WEBM_TEST ]]; then
  "$SNAPPERDROP_FFMPEG" -nostdin -v error -i "$movie" -c:v libvpx-vp9 -an "$SNAPPERDROP_VIDEO_SAMPLE/area.webm"
  movie="$SNAPPERDROP_VIDEO_SAMPLE/area.webm"
fi
sum=$(sha256sum "$movie" | cut -d' ' -f1)
pid=
finish(){
  if [[ -n $pid ]]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" || true
    pid=
  fi
}
trap finish EXIT
drop(){
  local window
  window=$(timeout 30 xdotool search --sync --onlyvisible --name "$1" | tail -1)
  xdotool windowmove "$window" 90 80 windowsize "$window" 870 615 windowraise "$window" windowfocus "$window"
  sleep 3
  timeout 45 cargo test --locked --lib isolated_drop_into_local_app -- --ignored --test-threads=1
}
mkdir -p "$work/profile" "$work/SnapperDropReceiver"
# Fresh offline profile, isolated from user sessions and without a network upload.
MOZ_AUTOMATION=1 firefox --offline --marionette --no-remote --profile "$work/profile" \
  "file://$PWD/tests/video-drop.html#$sum" >"$work/firefox.log" 2>&1 &
pid=$!
drop SnapperDropProbe
timeout 10 xdotool search --sync --onlyvisible --name SnapperVerified
echo "Firefox verified one $movie against the original SHA-256"
finish
thunar "$work/SnapperDropReceiver" >"$work/thunar.log" 2>&1 &
pid=$!
drop SnapperDropReceiver
for unused in {1..40}; do
  if cmp -s "$movie" "$work/SnapperDropReceiver/${movie##*/}"; then break; fi
  sleep .25
done
cmp "$movie" "$work/SnapperDropReceiver/${movie##*/}"
echo "Thunar copied $movie byte for byte"
finish

# Run only on the private X server with the GTK bridge and AT-SPI installed.
if [[ ${SNAPPERDROP_GTK_CHECK:-} == run ]]; then
  NO_AT_BRIDGE=0 GTK_A11Y=1 python3 tests/gtk-controls.py >"$work/gtk.log" 2>&1 &
  pid=$!
  wid=$(timeout 10 xdotool search --sync --onlyvisible --name SnapperInputFixture | tail -1)
  xdotool windowfocus "$wid"
  sleep 1
  SNAPPERDROP_GTK_FIXTURE="$wid" cargo test --locked --lib isolated_gtk_shortcut_movie -- --ignored --test-threads=1 --nocapture
  finish
fi

# The optional audio test creates its own server with no physical inputs or outputs.
case ${SNAPPERDROP_VIRTUAL_AUDIO:-} in
  run|sync) ;;
  *) exit 0 ;;
esac
export PULSE_RUNTIME_PATH="$work/pulse" PULSE_STATE_PATH="$work/state"
mkdir -p "$PULSE_RUNTIME_PATH" "$PULSE_STATE_PATH"
export PULSE_SERVER="unix:$work/run/pulse-lab" SNAPPERDROP_PULSE_LAB="unix:$work/run/pulse-lab"
cat >"$work/isolated.pa" <<EOF
load-module module-native-protocol-unix socket=$work/run/pulse-lab
load-module module-null-sink sink_name=virtualout rate=48000 channels=2
load-module module-null-sink sink_name=virtualmic rate=48000 channels=2
set-default-sink virtualout
set-default-source virtualmic.monitor
EOF
pulseaudio --daemonize=no --high-priority=no --realtime=no --disable-shm --use-pid-file=no \
  --exit-idle-time=-1 -n -F "$work/isolated.pa" >"$work/audio.log" 2>&1 &
pid=$!
sleep 1
kill -0 "$pid"
[[ $(pactl list short sources | wc -l) = 2 ]]
pactl list short sources | grep virtualout.monitor
pactl list short sources | grep virtualmic.monitor
# Long mode timestamps the generated signals with the same clock as the flashes.
if [[ $SNAPPERDROP_VIRTUAL_AUDIO == sync ]]; then
export SNAPPERDROP_SYNC=run
cargo test --locked --lib isolated_pulse_sync --no-run
for device in virtualmic virtualout;do
  python3 - "$device" <<'PY' | pacat --latency-msec=20 --playback --device="$device" --rate=48000 --channels=2 --format=s16le >/dev/null 2>&1 &
import os,sys,struct,time,fcntl,signal
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
fcntl.fcntl(1,fcntl.F_SETPIPE_SZ,4096)
amplitude=(-4800,0) if sys.argv[1]=='virtualmic' else (0,4800)
pulse=struct.pack('<hh',*amplitude)*96+bytes(384*4)
silence=bytes(480*4)
previous=int(time.time())
for n in range(64000):
    now=int(time.time())
    os.write(1, pulse if now!=previous else silence)
    previous=now
PY
done
sleep 3
[[ $(pactl list short sink-inputs | wc -l) = 2 ]]
cargo test --locked --lib isolated_pulse_sync -- --ignored --test-threads=1 --nocapture
node scripts/verify-recording-sync.mjs "$SNAPPERDROP_VIDEO_SAMPLE"
exit 0
fi

for device in virtualmic virtualout;do
  python3 - "$device" <<'PY' | pacat --latency-msec=20 --playback --device="$device" --rate=48000 --channels=2 --format=s16le &
import signal,struct,sys
signal.signal(signal.SIGPIPE,signal.SIG_DFL)
sample=(-4800,0) if sys.argv[1]=='virtualmic' else (0,4800)
pulse=struct.pack('<hh',*sample)*96+bytes(4704*4)
for i in range(500):
    sys.stdout.buffer.write(pulse)
PY
done
# Wait for the null sinks to leave the initial idle interval before measuring.
for unused in {1..40}; do
  if [[ $(pactl list short sink-inputs | wc -l) = 2 ]];then break;fi
  sleep .1
done
[[ $(pactl list short sink-inputs | wc -l) = 2 ]]
sleep 3
cargo test --locked --lib isolated_pulse_audio -- --ignored --test-threads=1
