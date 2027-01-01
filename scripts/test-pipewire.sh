#!/usr/bin/env bash
# A standalone PipeWire graph with one generated video source. No session manager.
set -euo pipefail
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
export PATH="$CARGO_HOME/bin:$PATH"
work=$(mktemp -d /tmp/snapperdrop-pw.XXXXXXXX)
export HOME="$work" XDG_RUNTIME_DIR="$work" PIPEWIRE_RUNTIME_DIR="$work"
export SNAPPERDROP_PIPEWIRE_LAB="$work" PIPEWIRE_REMOTE=pipewire-0
unset DBUS_SESSION_BUS_ADDRESS DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET
pids=()
finish() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  wait || true
  echo "PipeWire test files in $work"
}
trap finish EXIT
flags=$(pkg-config --cflags --libs libpipewire-0.3)
# shellcheck disable=SC2086
cc tests/pipewire-source.c -o "$work/source" $flags
# Load just the native protocol and factories needed by our two video nodes.
cat >"$work/private.conf" <<'EOF'
context.properties = { core.daemon = true core.name = pipewire-0 }
context.spa-libs = { support.* = support/libspa-support }
context.modules = [
  { name = libpipewire-module-protocol-native }
  { name = libpipewire-module-client-node }
  { name = libpipewire-module-access }
  { name = libpipewire-module-link-factory }
]
EOF
pipewire -c "$work/private.conf" >"$work/daemon.log" 2>&1 &
pids+=("$!")
for _ in {1..50}; do [[ -S $work/pipewire-0 ]] && break; sleep .1; done
[[ -S $work/pipewire-0 ]]
"$work/source" >"$work/source.log" 2>&1 &
pids+=("$!")
for _ in {1..50}; do
  if pw-link -o | grep -q '^SnapperFixture:out_0$'; then break; fi
  sleep .1
done
node=$(pw-dump | python3 -c '
import json,sys
nodes = [v for v in json.load(sys.stdin) if v["type"].endswith(":Node")]
sources = [v for v in nodes if v["info"]["props"].get("media.class") == "Video/Source"]
assert len(sources) == 1 and sources[0]["info"]["props"]["node.name"] == "SnapperFixture"
print(sources[0]["id"])')
export SNAPPERDROP_PIPEWIRE_NODE="$node"
# The private graph has no automatic routing. Link only this fixture to GStreamer.
(
  while true; do
    pw-link -L SnapperFixture:out_0 gst-launch-1.0:in_0 >/dev/null 2>&1 || true
    sleep .15
  done
) &
pids+=("$!")
cargo test --locked --lib wayland_private_pipewire_fd -- --ignored --nocapture
