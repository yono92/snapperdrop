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

Use a trusted copy of the original [Gyan essentials archive](https://www.gyan.dev/ffmpeg/builds/) matching **both** pins below. A moving download URL may now serve a different release. Do not change the pins to make a download pass. The command has no network access. Run from the repository root with the release tool and Windows SDK on PATH.

```powershell
snapper-release pack windows-x64 --candidate
snapper-release media-candidate windows-x64 <vendor-zip>
snapper-release media-candidate windows-x64 <vendor-zip> --msix
.\scripts\test-windows-media.ps1 -Candidates artifacts\candidates\0.1.0-preview.9 -LibraryTests <matching-release-library-test-exe>
```

Supply a release-mode library test executable built from the same app revision. The script unpacks into scratch space, checks hashes and runs six synthetic tests per format with the override removed and PATH restricted. It decodes both test impulses and checks the muted review for unintended audio. It exercises the media library beside the extracted encoder. Actual Windows app registration and Store certification are separate checks.

| Evidence from the evaluated build | Value |
| --- | --- |
| Vendor | Gyan FFmpeg 9.1 essentials, Windows x64, static |
| ZIP | 119467219 bytes · `b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd` |
| ffmpeg.exe | `ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07` |
| Vendor-reported upstream revision | [74e4393595](https://github.com/FFmpeg/FFmpeg/commit/74e4393595) |
| License in vendor README | GPL v3 · configuration includes `--enable-gpl`, `--enable-version3` and `--enable-libx264` |
| Files added | `ffmpeg.exe`, `FFmpeg-GPLv3.txt`, `FFmpeg-README.txt`, `MEDIA.txt` |

## Before any redistribution of the media build

The hashes establish which bytes were tested. They do not establish distribution rights. The vendor README identifies an upstream commit. The complete corresponding source for this static binary, including covered dependencies and build scripts, has yet to be verified.

1. Review the actual build configuration, linked libraries and their terms against [FFmpeg licensing](https://ffmpeg.org/legal.html) and [FFmpeg license options](https://ffmpeg.org/doxygen/trunk/md_LICENSE.html). Keep the vendor notices and license texts. Do not describe this build as LGPL-only.
2. For any proposed public download, identify and test a compliant source-delivery route under [GPLv3 section 6](https://raw.githubusercontent.com/FFmpeg/FFmpeg/master/COPYING.GPLv3). Collect the exact corresponding sources, patches and scripts, record their hashes, verify download access and document any modifications. If the vendor build cannot be matched, keep the external encoder or build from audited inputs. A link to the current upstream tree does not complete this check.
3. Review separate program distribution, third-party notices, applicable codec rights and Store terms for the intended channels. Resolve the app's own licensing decision independently. The test tool grants no license for SnapperDrop.
4. A public bundle would also need a reviewed update format covering every installed file, authenticated replacement and rollback, encoder security updates, package signing and end-to-end tests. Keep the current strict Windows ZIP validator in place.

## 한국어

일반 Windows ZIP·Store MSIX, macOS, Linux ZIP·AppImage는 외부 FFmpeg를 사용합니다. DEB는 APT가 배포판의 FFmpeg를 함께 설치하도록 필수 의존성을 선언합니다. 화면 캡처만 사용할 때는 인코더가 필요하지 않습니다.

Windows **Media** 두 파일은 FFmpeg를 함께 넣어 시험하는 로컬 전용 패키지입니다. 앱과 같은 폴더에 실행 파일과 라이선스, 공급자 설명서를 둡니다. 절대 경로로 지정한 `SNAPPERDROP_FFMPEG`가 우선합니다. 이 패키지를 GitHub 릴리스·업데이트 피드·Store에 올리지 마세요.

해당 빌드는 공급자 문서상 GPL v3입니다. 배포 전에는 정적 링크에 포함된 라이브러리, 대응 소스와 빌드 스크립트, 소스 제공 방법, 코덱과 각 배포 채널의 조건을 검토해야 합니다. 지금 단계에서는 일반 배포본과 동봉 시험본을 분리합니다.
