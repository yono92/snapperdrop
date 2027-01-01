# FFmpeg 9.1 · Windows x64 software encoder

This directory builds a separate Windows executable for the SnapperDrop recording tests. It replaces the earlier Gyan experiment for new local packages. The current source kit corresponds only to the new build. It is unsuitable as source for any other vendor binary.

## Rebuild from source

Use a fresh, writable directory on x86-64 Linux with a path containing no spaces. The tested build environment used Ubuntu 22.04, GCC 11 for host tools, MinGW-w64 GCC 10.3 POSIX for the target, GNU Make, NASM, pkg-config, Perl, Python 3, Bash, coreutils, sed, tar, gzip and xz. Use the POSIX variant of the x86_64-w64-mingw32 compiler. The Ubuntu packages include gcc, libc6-dev, g++-mingw-w64-x86-64-posix, make, nasm and pkg-config.

1. Extract the source ZIP. All five original archives, build commands, toolchain notices and source URLs are included. If starting from a Git checkout, copy the three files in scripts/ffmpeg to a fresh directory. Run `python3 assemble.py --urls` and download each listed archive under its original filename in `sources/`.
2. Run `bash build.sh` in that directory. No network access is needed. Each input must match the SHA-256 in the build script before extraction. The script creates a separate prefix and builds zlib, x264, Opus, libvpx and FFmpeg. See `logs/` for each stage. Set JOBS to limit parallelism.
3. Use `ffmpeg.exe` in a fresh test directory beside the Windows candidate executable. You can replace this separate program or select another build via the absolute SNAPPERDROP_FFMPEG environment variable. No installer, product key, code signature or network connection is required for this portable setup.
4. To make the source and packaging-input ZIPs from a fresh build, run `python3 assemble.py`. To reuse the included compiler notices, make the corresponding Ubuntu package copyright files available under `--compiler-docs <root>`. Check the notices against the actual toolchain. The input ZIP is for the packaging tool. It is not an end-user release.

The original source archives are unmodified. The script normalizes the generated libvpx configuration string so local scratch paths are omitted. Compiler versions and selected build options can affect checksums. A new build needs independent review and a pin update in the packaging tool. Never substitute it for an already reviewed asset.

## Scope

The software build enables GPL version 3 features, libx264, VP9, Opus, AAC, PNG and GIF. It disables network protocols, automatic library detection and external hardware encoder SDKs. It does not implement all the capabilities of general-purpose FFmpeg builds. The source ZIP includes licensing material in each upstream archive. The binary package carries the GPLv3 text and additional component notices.

Keep the matching source ZIP and checksums next to any proposed binary downloads. Check [GPL section 6](https://raw.githubusercontent.com/FFmpeg/FFmpeg/master/COPYING.GPLv3), [FFmpeg licensing](https://ffmpeg.org/legal.html), toolchain notices, codec rights and the terms of each intended channel before distribution. This source kit covers the independent encoder. It grants no license for SnapperDrop itself.
