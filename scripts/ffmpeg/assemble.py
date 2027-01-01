#!/usr/bin/env python3
"""Make a matched source kit and offline packaging input from a local build."""
import argparse
from hashlib import sha256
from pathlib import Path
import re
from zipfile import ZIP_STORED, ZipFile, ZipInfo

HERE = Path(__file__).resolve().parent
SOURCE = "SnapperDrop-FFmpeg-9.1-windows-x64-sources.zip"
INPUT = "SnapperDrop-FFmpeg-9.1-windows-x64-input.zip"
BASE = "https://deb.debian.org/debian/pool/main/"


def entries():
    script = (HERE / "build.sh").read_text(encoding="utf8")
    pins = re.findall(r"^unpack (\w+) ([a-f0-9]{64}) (\S+)$", script, re.MULTILINE)
    if [p[0] for p in pins] != ["ffmpeg", "x264", "vpx", "opus", "zlib"]:
        raise ValueError("Unexpected source list")
    return pins


def write_zip(path, files):
    with ZipFile(path, "x", compression=ZIP_STORED) as package:
        for name, data in sorted(files.items()):
            item = ZipInfo(name, (2027, 1, 1, 0, 0, 0))
            item.create_system = 3
            item.external_attr = 0o100644 << 16
            package.writestr(item, data)


def assemble(compiler_docs):
    sources = {name: (HERE / name).read_bytes() for name in ("build.sh", "assemble.py", "README.md")}
    inventory = []
    for _, digest, url in entries():
        path = Path("sources") / Path(url).name
        data = path.read_bytes()
        if sha256(data).hexdigest() != digest:
            raise ValueError(f"Unexpected source archive: {path.name}")
        sources[path.as_posix()] = data
        inventory.append(f"{digest}  {BASE}{url}")
    sources["SOURCES.txt"] = ("\n".join(inventory) + "\n").encode()
    licenses = []
    for name in ("ffmpeg/LICENSE.md", "x264/COPYING", "zlib/LICENSE", "opus/COPYING",
                 "opus/AUTHORS", "vpx/LICENSE", "vpx/PATENTS", "vpx/AUTHORS"):
        licenses.append((name, (Path("work") / name).read_bytes()))
    for name in ("gcc-mingw-w64-base", "mingw-w64-x86-64-dev"):
        data = (compiler_docs / name / "copyright").read_bytes()
        sources[f"toolchain/{name}.txt"] = data
        licenses.append((name, data))
    if Path(SOURCE).exists() or Path(INPUT).exists():
        raise FileExistsError("Use a clean output directory")
    binary = Path("ffmpeg.exe").read_bytes()
    gpl = Path("work/ffmpeg/COPYING.GPLv3").read_bytes()
    if binary[:2] != b"MZ" or b"Version 3, 29 June 2007" not in gpl:
        raise ValueError("Invalid executable or GPL text")
    if b"--prefix=/snapper-codecs " not in binary:
        raise ValueError("Rebuild with the normalized libvpx configuration")
    write_zip(Path(SOURCE), sources)
    digest = sha256(Path(SOURCE).read_bytes()).hexdigest()
    banner = (
        "FFmpeg 9.1 for Windows x64, built for local SnapperDrop testing.\n"
        "License: GPL v3. See FFmpeg-GPLv3.txt. Third-party notices follow.\n"
        "Software codecs only. No network protocols.\n"
        f"Source archive: {SOURCE}\nSHA-256: {digest}\n"
        f"ffmpeg.exe SHA-256: {sha256(binary).hexdigest()}\n"
        "This archive includes build scripts and the original source inputs.\n"
        "The libvpx generated configuration string uses a neutral build prefix.\n"
    ).encode()
    for name, data in licenses:
        banner += b"\n--- " + name.encode() + b" ---\n" + data + b"\n"
    root = "snapperdrop-ffmpeg-9.1/"
    write_zip(Path(INPUT), {root + "LICENSE": gpl, root + "README.txt": banner,
                            root + "bin/ffmpeg.exe": binary})
    for name in (SOURCE, INPUT, "ffmpeg.exe"):
        data = Path(name).read_bytes()
        print(sha256(data).hexdigest(), len(data), name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--urls", action="store_true", help="Print source URLs and exit")
    parser.add_argument("--compiler-docs", type=Path, default=Path("/usr/share/doc"))
    options = parser.parse_args()
    if options.urls:
        for _, _, suffix in entries():
            print(BASE + suffix)
    else:
        assemble(options.compiler_docs)
