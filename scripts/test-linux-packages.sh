#!/usr/bin/env bash
# Test only in a throwaway root. Never install packages into the host.
set -euo pipefail
scripts=$(cd "$(dirname "$0")" && pwd)
dir=$(realpath "${1:?Pass the directory containing the DEB and AppImage}")
(cd "$dir" && sha256sum -c SHA256SUMS.txt)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/설치 시험" "$work/home" "$work/root"
export HOME="$work/home" XDG_CONFIG_HOME="$work/home/config" XDG_DATA_HOME="$work/home/data"
cd "$work/설치 시험"
cp "$dir/"*.AppImage app.AppImage
chmod +x app.AppImage
./app.AppImage --appimage-extract >/dev/null
root="$work/root"
mkdir -p "$root/var/lib/dpkg/updates" "$root/var/log" "$root/home/test/Captures"
touch "$root/var/lib/dpkg/status"
echo 'preserve me' >"$root/home/test/Captures/example.mp4"
isolated_dpkg() {
  dpkg --root="$root" --force-not-root --force-depends --no-triggers "$@"
}
for n in 1 2; do
  isolated_dpkg --install "$dir/"*.deb
  cmp squashfs-root/usr/bin/snapperdrop "$root/usr/bin/snapperdrop"
  desktop-file-validate "$root/usr/share/applications/io.github.yono92.SnapperDrop.desktop"
done
python3 - "$root" <<'PY'
import json, pathlib, subprocess, sys
for p in [pathlib.Path("squashfs-root/AppRun").resolve(), pathlib.Path(sys.argv[1])/"usr/bin/snapperdrop"]:
    d=p.parent
    req = [dict(id=1,method="initialize",params=dict(protocolVersion="2025-06-18",clientInfo=dict(name="qa",version="1"),capabilities={})),dict(method="notifications/initialized",params={}),dict(id=2,method="tools/list",params={}),dict(id=3,method='tools/call',params=dict(name='request_video_review',arguments=dict(path='never-allow.mp4')))]
    run=subprocess.run([p,'--mcp'], cwd=d, input=''.join(json.dumps(dict(jsonrpc='2.0',**q))+'\n' for q in req), text=True, capture_output=True, timeout=15)
    assert run.returncode==0,run.stderr[:220]
    r=[json.loads(l) for l in run.stdout.splitlines()]
    print([v["name"] for v in r[1]["result"]["tools"]],r[2]['error']['code'])
    assert len(r[1]['result']['tools'])==6 and r[2]['error']['code']==-32602
PY
if [[ ${SNAPPERDROP_X11_TEST:-} == 1 ]]; then
  bash "$scripts/test-support-linux.sh" "$PWD/squashfs-root/AppRun"
  bash "$scripts/test-support-linux.sh" "$root/usr/bin/snapperdrop"
fi
isolated_dpkg --remove snapperdrop
test ! -e "$root/usr/bin/snapperdrop"
grep -Fxq 'preserve me' "$root/home/test/Captures/example.mp4"
echo 'Verified both entry points, isolated reinstall, removal and file retention'
