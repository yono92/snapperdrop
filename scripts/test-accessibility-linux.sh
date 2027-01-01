#!/usr/bin/env bash
# Manual release gate. Always use a private X server and session bus.
set -euo pipefail
if [[ ${1:-} == private-bus ]]; then
  [[ $SNAPPERDROP_XVFB == isolated && $DISPLAY =~ ^:[1-9][0-9]{2,3}$ && -f $XAUTHORITY ]]
  export GSETTINGS_BACKEND=memory
  /usr/libexec/at-spi-bus-launcher --launch-immediately --a11y=1 &
  broker=$!
  trap 'kill "$broker" 2>/dev/null || true' EXIT
  gdbus wait --session --timeout 10 org.a11y.Bus
  bash "$0" inside "$2"
  exit
fi
if [[ ${1:-} != inside ]]; then
  exe=$(realpath "${1:?Pass an extracted Linux candidate or AppRun}")
  tmp=$(mktemp -d)
  trap 'rm -rf -- "$tmp"' EXIT
  unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS AT_SPI_BUS_ADDRESS
  export HOME="$tmp" XDG_RUNTIME_DIR="$tmp/runtime" XDG_CONFIG_HOME="$tmp/config"
  export XDG_DATA_HOME="$tmp/data" XDG_CACHE_HOME="$tmp/cache"
  mkdir -m 700 "$XDG_RUNTIME_DIR"
  export SNAPPERDROP_XVFB=isolated
  xvfb-run --auto-servernum --server-num=170 -s '-screen 0 1920x1200x24 -noreset -nolisten tcp' \
    dbus-run-session -- bash "$0" private-bus "$exe"
  exit
fi
[[ $SNAPPERDROP_XVFB == isolated && $DISPLAY =~ ^:[1-9][0-9]{2,3}$ && -f $XAUTHORITY && -x $2 ]]
export XDG_SESSION_TYPE=x11 GDK_BACKEND=x11 NO_AT_BRIDGE=0 GTK_A11Y=1
unset WAYLAND_DISPLAY WAYLAND_SOCKET
fixture="$(cd "$(dirname "$0")/.." && pwd)/tests/gtk-controls.py"
python3 - "$fixture" "$2" <<'PY'
import os
import subprocess
import sys
import time
from contextlib import contextmanager

import pyatspi


@contextmanager
def window(args, title, scale):
    env = dict(os.environ, WINIT_X11_SCALE_FACTOR=str(scale))
    process = subprocess.Popen(args, env=env)
    try:
        window_id = subprocess.check_output(
            ["xdotool", "search", "--sync", "--onlyvisible", "--all",
             "--pid", str(process.pid), "--name", title],
            timeout=15, text=True
        ).splitlines()[-1]
        info = subprocess.check_output(
            ["xdotool", "getwindowgeometry", "--shell", window_id], text=True
        )
        geometry = dict(item.split("=", 1) for item in info.splitlines())
        subprocess.run(["xdotool", "windowfocus", window_id], check=True)
        yield process.pid, (int(geometry["WIDTH"]), int(geometry["HEIGHT"]))
    finally:
        if process.poll() is None:
            process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def count_roles(pid):
    def count(node):
        named = bool(node.name) and node.getRole() == pyatspi.ROLE_PUSH_BUTTON
        results = [count(child) for child in node if child is not None]
        return 1 + sum(r[0] for r in results), int(named) + sum(r[1] for r in results)

    for _ in range(25):
        time.sleep(0.1)
        result = (0, 0)
        for app in pyatspi.Registry.getDesktop(0):
            if app.get_process_id() == pid:
                result = count(app)
                if result[1]:
                    return result
    return result


def verify_actions(pid):
    def lookup(name):
        def find(node):
            if node.name == name:
                return node
            for child in node:
                match = find(child)
                if match is not None:
                    return match
        for app in pyatspi.Registry.getDesktop(0):
            if app.get_process_id() == pid:
                return find(app)

    def expect(name, state=None):
        for _ in range(40):
            node = lookup(name)
            if node is not None and (state is None or node.getState().contains(state)):
                return node
            time.sleep(.05)
        raise RuntimeError(f"Missing accessible control or state for {name}")

    subprocess.run(["xdotool", "key", "Tab"], check=True)
    expect("한국어", pyatspi.STATE_FOCUSED)
    for locale, settings in [("한국어", "설정"), ("English", "Settings")]:
        if not expect(locale).queryAction().doAction(0):
            raise RuntimeError("AT-SPI click failed")
        expect(locale, pyatspi.STATE_CHECKED)
        expect(settings)
    print("AT-SPI focus, language toggles, translated buttons verified", flush=True)


with window([sys.executable, sys.argv[1]], "^SnapperInputFixture", 1) as (pid, _):
    nodes, buttons = count_roles(pid)
    if not buttons:
        raise RuntimeError("The GTK positive control is invisible to AT-SPI")
    print(f"GTK control: nodes={nodes}, named buttons={buttons}", flush=True)
    missing = []
    for scale in [1, 1.25, 1.5, 2]:
        with window([sys.argv[2]], "^SnapperDrop", scale) as (pid, dimensions):
            nodes, buttons = count_roles(pid)
            print(f"Scale {scale}: size={dimensions}, nodes={nodes}, named buttons={buttons}", flush=True)
            if scale == 1:
                baseline = dimensions
            if any(abs(base * scale - value) > 1 for base, value in zip(baseline, dimensions)):
                raise RuntimeError(f"Unexpected window size at scale {scale}")
            if not buttons:
                missing.append(scale)
            else:
                verify_actions(pid)
    if missing:
        sys.exit(f"AT-SPI cannot find a named SnapperDrop button at scales {missing}")
PY
