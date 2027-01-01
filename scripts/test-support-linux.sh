#!/usr/bin/env bash
# Run an extracted candidate in its own X server, test home and session bus.
set -euo pipefail
if [[ ${1:-} != inside ]]; then
  exe=$(realpath "${1:?Pass the extracted candidate executable or AppRun}")
  unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS
  exec xvfb-run --auto-servernum --server-num=170 -s '-screen 0 1280x960x24 -noreset -nolisten tcp' \
    dbus-run-session -- bash "$0" inside "$exe"
fi
[[ $DISPLAY =~ ^:[1-9][0-9]{2,3}$ && -f $XAUTHORITY && -x $2 ]]
export XDG_SESSION_TYPE=x11
unset WAYLAND_DISPLAY WAYLAND_SOCKET
python3 - "$2" <<'PY'
import json, os, pathlib, subprocess, sys, tempfile, time

def xdo(*args):
    return subprocess.check_output(["xdotool", *args], text=True).strip()

def expect(fn):
    for _ in range(60):
        if fn():
            return
        time.sleep(0.1)
    raise AssertionError(fn.__name__)

def keys(*names):
    for name in names:
        assert app.poll() is None and xdo("getwindowpid", window) == str(app.pid)
        xdo("windowfocus", "--sync", window)
        assert xdo("getwindowfocus") == window
        xdo("key", "--delay", "35", name)
        time.sleep(0.18)

with tempfile.TemporaryDirectory(prefix="support-", dir="/tmp") as home:
    root = pathlib.Path(home)
    env = os.environ.copy()
    for var in ["HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "TMPDIR", "XDG_RUNTIME_DIR"]:
        path = root / var
        path.mkdir(mode=0o700)
        env[var] = str(path)
    config = root / "XDG_CONFIG_HOME" / "SnapperDrop"
    settings = config / "settings.json"
    reports = config / "Diagnostics"
    for case in ("new", "upgrade", "rollback", "corrupt"):
        if case in ("upgrade", "rollback"):
            prefs = json.loads(settings.read_text())
            prefs["notes_version"] = [0, 1, 0, 1] if case == "upgrade" else [99, 0, 0, 0]
            settings.write_text(json.dumps(prefs))
        elif case == "corrupt":
            settings.write_text("{bad")
        app = subprocess.Popen([sys.argv[1]], env=env)
        try:
            search = ["xdotool", "search", "--sync", "--onlyvisible", "--pid", str(app.pid)]
            window = subprocess.check_output(search, timeout=12, text=True).strip().splitlines()[-1]
            time.sleep(0.7)
            assert "SnapperDrop" in xdo("getwindowname", window)
            if case == "new":
                assert not settings.exists()
                keys("Tab", "Return", "Escape")
                expect(settings.exists)
                prefs = json.loads(settings.read_text())
                assert prefs["guide_seen"] and prefs["locale"] == "korean"
                current = prefs["notes_version"]
                assert current and not prefs["mcp_enabled"]
                keys("F1", "Tab", "Tab", "Tab", "Return", "Escape")
                assert not list(reports.glob("*.json"))
                # Simulate an unwritable destination even when running as root.
                reports.write_text("private-test-sentinel")
                before = set(config.rglob("*"))
                keys("Tab", "Tab", "Tab", "Return", "Tab", "Return")
                time.sleep(0.5)
                assert reports.read_text() == "private-test-sentinel"
                assert set(config.rglob("*")) == before
                reports.unlink()
                keys("Tab", "Return")
                expect(lambda: len(list(reports.glob("*.json"))) == 1)
                report = next(reports.glob("*.json")).read_text()
                assert home not in report and "private-test-sentinel" not in report
                assert set(json.loads(report)) == {"schema", "version", "os", "arch", "install", "locale",
                                                   "format", "encoder_preference", "events"}
                assert json.loads(report)["schema"] == 1
                keys("Escape", "Tab", "Return", "Tab", "Tab", "Return")
                assert json.loads(settings.read_text())["locale"] == "english"
                print("Guide, keyboard, cancel, blocked export, retry, language switch:", json.loads(report)["install"])
            elif case == "upgrade":
                keys("Escape")
                expect(lambda: json.loads(settings.read_text())["notes_version"] == current)
                assert json.loads(settings.read_text())["locale"] == "english"
            elif case == "rollback":
                assert json.loads(settings.read_text())["notes_version"] == [99, 0, 0, 0]
            else:
                assert settings.read_text() == "{bad"
            assert not list(config.rglob("*.png")) and not list(config.rglob("*.mp4"))
            print("Verified", case, flush=True)
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=10)
            # Let Xvfb reset after its last client disconnects.
            time.sleep(0.7)
PY
