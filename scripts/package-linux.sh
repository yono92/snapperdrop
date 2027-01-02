#!/usr/bin/env bash
# Repackage a tested Linux candidate without rebuilding its binary or downloading tools.
set -euo pipefail
umask 022
[[ $# == 3 && $(uname -sm) == "Linux x86_64" ]] || {
  echo 'Usage: bash scripts/package-linux.sh ZIP-DIRECTORY RUNTIME-X86_64 NEW-OUTPUT-DIRECTORY' >&2
  exit 2
}
root=$(cd "$(dirname "$0")/.." && pwd)
input=$(realpath "$1")
runtime=$(realpath "$2")
out=$(realpath -m "$3")
# WSL may read a Windows checkout with CRLF line endings.
version=$(sed -n 's/^version = "\([^"]*\)"[[:space:]]*$/\1/p' "$root/Cargo.toml" | head -1)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-preview\.[0-9]+)?$ ]]
debversion=${version/-preview./~preview.}
# AppImage/type2-runtime, GitHub release asset 657374641
[[ $(sha256sum < "$runtime" | cut -d' ' -f1) == 617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46 ]] || {
  echo 'Unrecognized AppImage runtime' >&2
  exit 1
}
zip=SnapperDrop-Linux-x64.zip
[[ $(cat "$input/SHA256SUMS.txt") == "$(cd "$input" && sha256sum "$zip")" ]] || {
  echo 'Linux candidate checksum mismatch' >&2
  exit 1
}
[[ ! -e $out && ! -L $out ]] || { echo 'Choose a new output directory' >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
id=io.github.yono92.SnapperDrop
cd "$tmp"
python3 - "$input/$zip" "$id" <<'PY'
import pathlib, struct, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    expected = ["snapperdrop", "SnapperDrop.release", "THIRD-PARTY-NOTICES.txt",
                sys.argv[2] + ".desktop", sys.argv[2] + ".png"]
    assert sorted(z.namelist()) == sorted("SnapperDrop/" + name for name in [""] + expected)
    for name in expected:
        item = z.getinfo("SnapperDrop/" + name)
        assert item.file_size <= 128 * 1024 * 1024
        pathlib.Path(name).write_bytes(z.read(item))
    assert pathlib.Path("SnapperDrop.release").read_bytes() == b"SnapperDrop-Linux-x64-v1\ncandidate\n"
    assert struct.unpack(">II", pathlib.Path(sys.argv[2]+".png").read_bytes()[16:24]) == (128, 128)
    elf = pathlib.Path("snapperdrop").read_bytes()[:20]
    assert elf[:6] == b"\x7fELF\x02\x01" and elf[18:20] == b"\x3e\x00"
PY
desktop-file-validate "$id.desktop"
install -Dm755 snapperdrop tree/usr/bin/snapperdrop
install -Dm644 "$id.desktop" "tree/usr/share/applications/$id.desktop"
install -Dm644 "$id.png" "tree/usr/share/icons/hicolor/128x128/apps/$id.png"
install -Dm644 THIRD-PARTY-NOTICES.txt tree/usr/share/doc/snapperdrop/copyright
mkdir result
deb="snapperdrop_${debversion}_amd64.deb"
image="SnapperDrop-$version-x86_64.AppImage"
mkdir tree/DEBIAN
cat >tree/DEBIAN/control <<EOF
Package: snapperdrop
Version: $debversion
Section: graphics
Priority: optional
Architecture: amd64
Maintainer: SnapperDrop contributors <yono92@users.noreply.github.com>
Depends: libc6 (>= 2.35), libgcc-s1, libxkbcommon0, libx11-6, libxcursor1, libxi6, libxrandr2, libwayland-client0, libvulkan1, libfontconfig1, ffmpeg
Recommends: xdg-desktop-portal, libpipewire-0.3-0, gstreamer1.0-tools, gstreamer1.0-pipewire, gstreamer1.0-plugins-good, xdg-utils
Description: Capture screenshots and drag files to other desktop apps
 Local screenshot and screen recording utility. Test candidate.
EOF
dpkg-deb --root-owner-group --build tree "result/$deb"
dpkg-deb --info "result/$deb" >/dev/null
dpkg-deb --field "result/$deb" Depends | tr ',' '\n' | grep -Ex '[[:space:]]*ffmpeg[[:space:]]*' >/dev/null
dpkg-deb --extract "result/$deb" unpacked
cmp snapperdrop unpacked/usr/bin/snapperdrop
mv tree/DEBIAN control
install -m644 "$id.desktop" "$id.png" tree/
ln -s "$id.png" tree/.DirIcon
cat >tree/AppRun <<'EOF'
#!/bin/sh
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
export APPIMAGE="${APPIMAGE:-$here/AppRun}"
export PATH="$here/usr/bin:$PATH"
exec "$here/usr/bin/snapperdrop" "$@"
EOF
chmod 755 tree/AppRun
mksquashfs tree filesystem -noappend -all-root -comp gzip -processors 2 -quiet -no-progress
cat "$runtime" filesystem >"result/$image"
chmod 755 "result/$image"
"result/$image" --appimage-extract >/dev/null
cmp snapperdrop squashfs-root/usr/bin/snapperdrop
test -x squashfs-root/AppRun
(cd result && sha256sum "$deb" "$image" >SHA256SUMS.txt && sha256sum -c SHA256SUMS.txt)
mkdir -- "$out"
cp -p result/* "$out/"
