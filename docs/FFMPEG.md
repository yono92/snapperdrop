# FFmpeg packaging and release checks

[한국어](#한국어) · [Recording guide](RECORDING.md) · [Release procedure](RELEASE.md)

## Preview 9 delivery

| Package | Where the encoder comes from |
| --- | --- |
| Windows portable ZIP and Store MSIX | The user installs a compatible build. The ordinary Windows ZIP keeps its four-file update format. |
| Windows **Media** ZIP and **Media LocalTest** MSIX | A pinned, unmodified FFmpeg executable beside the app, for local evaluation only. These archives stay outside release assembly, Store submissions and update feeds. |
| Debian / Ubuntu candidate | The DEB declares `ffmpeg` in `Depends`. Install with a dependency resolver such as APT. The package contains no FFmpeg binary. |
| Linux ZIP, AppImage, macOS | Install FFmpeg separately. On macOS the app also probes the two standard Homebrew paths. |

The app starts FFmpeg as a separate process. It checks an absolute `SNAPPERDROP_FFMPEG` override first, then the app directory, absolute PATH entries and, on macOS, `/opt/homebrew/bin` and `/usr/local/bin`. Use trusted installation directories. For MSIX set an absolute override outside the installed package and restart. The app never downloads an encoder. Screenshots work independently.

MP4 requires libx264 in the software path. Verify AAC, PNG, GIF, libvpx-vp9 and libopus for the corresponding features. On Wayland the desktop portal, PipeWire and GStreamer are separate requirements. A package dependency alone does not confirm a working recording session.

## Build a local Windows media test

Start with the [offline encoder build](../scripts/ffmpeg/README.md). Use a fresh build directory. Keep the input and source archives beside each other. Both have to match the reviewed checksums. Windows packaging reads these files locally and never downloads an executable. A new compiler or codec revision needs a new review.

```powershell
snapper-release pack windows-x64 --candidate
snapper-release media-candidate windows-x64 .\encoder\SnapperDrop-FFmpeg-9.1-windows-x64-input.zip
snapper-release media-candidate windows-x64 .\encoder\SnapperDrop-FFmpeg-9.1-windows-x64-input.zip --msix
.\scripts\test-windows-media.ps1 -Candidates artifacts\candidates\0.1.0-preview.9 -LibraryTests <matching-release-library-test-exe>
```

Use the release-mode Rust library test executable from the same source revision. The smoke test checks hashes, removes alternate encoder paths and uses synthetic material only. It decodes AAC impulses from two inputs, checks for unwanted audio in the muted copy, and exercises MP4, WebM and trimming. Registration and Store certification require separate tests.

## Matched build for trial 022

| Item | Evidence |
| --- | --- |
| Build | FFmpeg 9.1 for Windows x64 with GPL and version 3 features. Network protocols and nonfree mode disabled. CPU encoding only. |
| Independent inputs | FFmpeg 9.1, x264 0.165.3223 revision 0480cb0, libvpx 1.17.0, Opus 1.6.1 and zlib 1.3.2 |
| Encoder SHA-256 | `7b51b6d89f298cc582b7ae618c65fffba517fc922b06e8cc4e929db848b986c8` |
| Input ZIP SHA-256 | `720799046911a1840cbb647ff34320b9f71147f4a97b4c0c709abec0a419aa8d` |
| Source ZIP SHA-256 | `f5a5c29315a93c341a126dad24eed88e723b56646c6d4d943c4bda689e1cec33` |
| Source filename | `SnapperDrop-FFmpeg-9.1-windows-x64-sources.zip` |
| Included with executable | GPLv3 text, component notices, source filename and digest, usage restrictions |

The five original archives were checked against the SHA-256 values in the corresponding Debian source control files. The [build script](../scripts/ffmpeg/build.sh) checks them again. Two separate build directories produced the same executable digest with this toolchain. The [kit assembler](../scripts/ffmpeg/assemble.py) retains the exact archives, scripts and toolchain notices. It also records the normalized configuration string for libvpx. This evidence is specific to this build.

The earlier [Gyan](https://www.gyan.dev/ffmpeg/builds/) essentials trial 021 used a different binary beginning with SHA-256 `ed8f66cb`. Its complete source is unverified. Keep that package local. Do not use the new source kit with the earlier binary.

## Conditions before redistribution

1. Review the linked libraries and their terms against [FFmpeg licensing](https://ffmpeg.org/legal.html) and [FFmpeg license options](https://ffmpeg.org/doxygen/trunk/md_LICENSE.html). Preserve notices and the full GPLv3 text. Review applicable codec rights, toolchain exceptions, the app's own distribution terms and channel requirements.
2. For a proposed download under [GPLv3 section 6](https://raw.githubusercontent.com/FFmpeg/FFmpeg/master/COPYING.GPLv3), provide the matched source ZIP alongside the binary with equivalent access at no extra cost. Test both from a clean machine. Preserve the original files, notices, patches and build instructions. Recheck this for every revision. A source kit alone does not establish legal clearance.
3. Keep public bundles out of the four-file updater until every installed file has authenticated replacement, rollback and encoder security maintenance. The release tool rejects Media input for a Store identity. Use the external-encoder route for the current Store draft.

## 한국어

일반 Windows ZIP·Store MSIX, macOS, Linux ZIP·AppImage는 외부 FFmpeg를 사용합니다. DEB는 배포판의 FFmpeg를 필수로 설치합니다.

022 Windows Media 시험본은 5개 원본 소스에서 직접 빌드한 소프트웨어 인코더를 사용합니다. 네트워크 프로토콜과 외부 GPU SDK는 꺼져 있습니다. 대응 소스 ZIP에는 같은 원본, 빌드·패키징 스크립트와 고지문이 있습니다. 두 빌드의 실행 파일 SHA-256이 일치했습니다. 기존 021 Gyan 동봉판에는 이 소스를 사용할 수 없습니다.

공개 전에는 대응 소스의 동등한 다운로드 접근성, 고지문, 개별 라이브러리 및 코덱과 채널 조건, 업데이트·복구 방식을 검토하세요. 이번 GitHub·Store 검토본은 외부 인코더 방식으로 유지합니다.
