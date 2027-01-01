# SnapperDrop 0.1.0 배포 절차

See [FFmpeg delivery and redistribution checks](FFMPEG.md) before packaging video support. Keep the local Windows Media archives outside release and Store inputs.

## Four desktop channels

[016](../specs/016-desktop-release/spec.md) adds three Unix targets. [Desktop verification](../.github/workflows/desktop.yml) runs on manual dispatch. It runs host tests, builds Windows GNU, checks both Apple targets and uploads temporary Windows, macOS and Linux test ZIPs. A candidate carries a distinct marker, cannot be signed by the release tool and never enables automatic checks. The workflow has read-only repository access and no signing credentials.

1. Use a fresh version and the same source revision on each host. Run `cargo build --locked --features release-tools --bin snapper-release`. Run the resulting `target/debug/snapper-release` (`target\debug\snapper-release.exe` on Windows) from the repository root. The examples assume this executable is on PATH. `snapper-release --help` lists the commands. Outputs stay in ignored `artifacts/` directories.
2. Run `snapper-release pack windows-x64 --candidate` on Windows or `snapper-release pack linux-x64 --candidate` on Linux x64. On a Mac, install both Rust targets and repeat for `macos-arm64` and `macos-x64`. Check the included dependency inventory. Validate the extracted app on each actual target. The candidate uses an ad hoc signature on macOS. Windows test ZIPs carry a candidate flag in both the executable and the companion documents.
3. For distribution, replace `--candidate` with a reviewed notices file that includes each target dependency URL on its own line and the required license texts. On macOS set `SNAPPERDROP_APPLE_IDENTITY` to your Developer ID Application signing identity and `SNAPPERDROP_NOTARY_PROFILE` to your Keychain profile name. The tool verifies the signature before submitting to Apple, waits for an explicit `Accepted` response, staples and validates the ticket, then checks Gatekeeper and the signature. Use it only for an authorized release. Review the final ZIP and checksum. See [Apple’s notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).
4. Put the three reviewed package directories under `<set>/<channel>/`. Follow the Windows checklist below and place its ZIP and signed feed under `<set>/windows-x64/`. Retain each target’s SHA256SUMS.txt beside its ZIP. On the original Windows signing account run `snapper-release check-key`, `snapper-release inspect <channel> <set>/<channel>` and then `snapper-release sign <channel> <set>/<channel>` for each unsigned feed. Signing pins the OS, architecture, version, size, archive digest and executable digest. The key stays in Windows CNG. Keep test keys separate.
5. Run `snapper-release assemble <set>` to verify all four ZIPs and signatures and produce `ready-v<version>/` with four ZIPs, four feeds and a combined checksum file. Run the native package checks using `SNAPPER_VERIFY_PACKAGE` on each host. Test an upgrade from the prior version, including startup failure and restoration, before publishing.
6. After approval, attach only the nine verified files to the corresponding GitHub release. Confirm all checksums from the public URLs. Activate each channel by copying its signed JSON unchanged into `updates/` on main. Verify using `SNAPPER_VERIFY_LIVE` on the matching platform. A feed change can stop offers. Installed clients need a higher signed version to recover from a faulty release.

For a preview with fewer than four channels, validate each included package separately. Combine only their ZIP checksum lines in `SHA256SUMS.txt`. Attach one signed JSON and one ZIP per approved channel, plus the combined checksums. Keep missing channels out of the download links and leave their feeds unchanged. Check the tag against the tested source revision and compare all public files with the originals before changing the feeds.

The distribution directory is the update unit on Unix. Keep the original folder name. No update helper runs with elevated privileges. See [update behavior](UPDATES.md) and [remaining checks](../specs/016-desktop-release/results.md).

## Windows preview checklist

1. Use a clean Windows 11 x64 GNU checkout with `windres` on PATH and the `rust-docs` component installed. Run the [full desktop suite](DEVELOPMENT.md), inspect both language renders and record the [manual checks](ROADMAP.md). Document any untested cases in the preview notes.
2. Review the Windows dependency licenses and runtime notices. For preview 2, the input was `THIRD-PARTY-NOTICES.txt` from [preview 1](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.1), verified against its ZIP checksum. Check new dependencies, toolchain versions and notice texts separately. The [Rust release tool](../tools/release/main.rs) checks version coverage only.
3. From the repository root run `snapper-release pack windows-x64 <path-to-reviewed-notices>`. This runs release tests, builds with remapped paths and stripped symbols, packages four files, verifies extracted hashes and writes `SHA256SUMS.txt` under `artifacts/release/<version>/windows-x64/`. Existing output directories are preserved. Check architecture, DLL imports and debug argument rejection on the extracted executable.
4. Verify that both READMEs, the start guide, Cargo version, release notes and tag agree. Publish the ZIP and checksum as a new GitHub prerelease only after approval. Download anonymously and verify the checksum and source commit. Keep older release files intact.
5. If a release must be withdrawn, redirect downloads to the previous known-good version and document why. Save captures and quit from the tray before switching versions.

## Portable update feed from Preview 4

The existing project is already pinned. Use `snapper-release check-key` to compare public keys. The explicit `init-key` command is for the first setup of an unpinned project only. It cannot replace an existing pin. Automated packaging and test jobs never initialize release keys.

1. Package the Windows x64 ZIP and review its four files. On the original release account run `snapper-release check-key` and `snapper-release sign windows-x64 <output-folder>`. The non-exportable Windows CNG key stays in the user's key store. The tool checks its public coordinates against `src/updates/public-key.hex`. Never reinitialize a missing key on a new machine. If access is lost, existing clients will need a manual upgrade to a new trust anchor.
2. Set `SNAPPER_VERIFY_PACKAGE` to the absolute output directory. Run `cargo test --locked verify_release_if_requested` and unset the variable. This checks the signature, archive, extraction, executable and rejection of tampering. Publish the ZIP, SHA256SUMS.txt and signed windows-x64.json under the matching release tag.
3. After verifying the published files, copy the signed JSON unchanged to `updates/windows-x64.json` on main. This separate commit activates the update for older clients. Allow for GitHub caching. Set `SNAPPER_VERIFY_LIVE=1` and rerun the same test, then unset the variable. Verify a client on the previous version can update and restart. Never reuse a version number or sign a test payload with the release key.
4. If a release is withdrawn, restore the previous signed feed and publish a higher version with the fix. Clients refuse downgrades. Publisher signing of Windows binaries is separate from update signing. MSIX does not use this feed.

## Windows distribution channels

Use [Published Windows update](../.github/workflows/windows-update.yml) on a disposable GitHub runner to test two published versions. Enter the full versions without `v`, for example `0.1.0-preview.4` and `0.1.0-preview.5`. The Rust test verifies both signed archives, starts the previous helper, waits for the first card to acknowledge startup and checks all four installed files. The second job damages a local copy of the ZIP and checks that the old app starts. The workflow never changes the public feeds. Running the same test outside Actions stops after staging.

Use the Windows SDK tools on PATH and the [reviewed notices](#windows-preview-checklist). All commands below run locally. They do not publish, reserve a name or buy a certificate.

### Microsoft Store MSIX

The local test manifest includes the disabled `SnapperDrop.Startup` task. A Store identity omits the task by default. To test a packaged build with the task, add the JSON boolean `"IncludeStartupTask": true` to a private copy of the identity. The task still starts disabled. Only an explicit choice in Windows integration requests activation. Verify actual sign-in, external disablement, policy, upgrade and uninstall before submitting a build with this option. See [012 results](../specs/012-windows-integration/results.md).

Run `snapper-release msix windows-x64 --candidate` for an unsigned packaging check. The local test identity is a placeholder. Do not install or submit this test artifact.

After registering and reserving **SnapperDrop**, copy the exact product identity from [Partner Center](https://partner.microsoft.com/dashboard) into an untracked file outside the repository. Supply `Name`, `Publisher`, `PublisherDisplayName` and `Version` as JSON strings. Use a monotonically increasing Store version such as `1.0.3.0` with a nonzero first component and a final zero. It is independent of the Cargo preview version.

```text
snapper-release msix windows-x64 <notices-file> --identity <identity-file>
```

The Rust tool invokes MakeAppx.exe from the Windows SDK directly, unpacks the result and checks the identity and files. Test packaged activation, shortcuts, the tray, capture, clipboard and dragging on Windows before submission. Explain the restricted `runFullTrust` capability during review. SnapperDrop runs as a desktop Win32 application to register global shortcuts, maintain a tray icon, select a window and transfer PNG files to other applications. See the [Store readiness checklist](https://learn.microsoft.com/en-us/windows/apps/publish/store-readiness-checklist) and [Store signing rules](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements). Store signing does not cover the GitHub download.

### Signed portable ZIP

Use a publicly trusted code-signing certificate available through the current user's Windows certificate store and key provider. Confirm that the publisher identity is suitable for public display. Keep PINs, tokens and private keys out of the repository. The certificate thumbprint selects the certificate. SHA-256 is used for the executable and RFC 3161 timestamp.

```text
snapper-release pack windows-x64 <notices-file> --authenticode <certificate-thumbprint> <timestamp-url>
```

Use the timestamp URL supplied by the certificate authority. With either signing argument present the Rust tool requires both and aborts on failure. [SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool) signs the staged EXE before compression. Both the staged and extracted binaries must pass verification with a matching signer and a timestamp. A remote service that does not expose a Windows key provider needs its own integration. Without signing arguments, ZIP packaging is allowed only for preview versions.

## Rust 배포 도구

프로젝트 루트에서 `cargo build --locked --features release-tools --bin snapper-release`로 도구를 빌드한다. Windows에서는 아래 명령으로 서명 없는 로컬 시험용 ZIP과 MSIX를 만든다. MSIX에는 Windows SDK의 MakeAppx.exe가 필요하다. 패키지를 설치하거나 스토어에 전송하지 않는다.

```text
target\debug\snapper-release.exe pack windows-x64 --candidate
target\debug\snapper-release.exe msix windows-x64 --candidate
```

파일은 `artifacts/candidates/<version>/`에 저장된다. 정식 ZIP에는 검토한 고지문을 지정한다. 업데이트 서명용 CNG 키는 기존 키를 사용하며, `check-key`는 공개키만 대조한다. 인증서, 키, 스토어 계정 정보와 빌드 결과물은 Git에 올리지 않는다.

## Windows Iced 시험판

프로젝트 루트에서 `cargo test --locked`와 `cargo build --release --locked`를 실행한다. 실행 파일은 `target/release/snapperdrop.exe`다. 미리보기 4부터 Windows ZIP 버전은 업데이트 안내의 서명을 검증한다. 실행 파일의 Windows 게시자 서명은 별도 절차다.

1. 실행 파일의 대상과 의존성, 개인 경로 노출 여부를 확인한다. 캡처, 편집, 트레이, 드래그를 검증하고 미시험 항목을 기록한다.
2. 실행 파일, 사용 안내와 해당 빌드의 라이선스 고지를 ZIP에 담는다. 압축을 풀어 원본과 대조한 뒤 ZIP의 SHA-256을 계산한다.
3. 배포 승인을 받은 새 버전만 [GitHub Releases](https://github.com/yono92/snapperdrop/releases)에 게시한다. 이전 버전의 파일을 덮어쓰지 않는다. README 링크와 로그인 없는 다운로드를 확인한다.

[기존 미리보기](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.1)는 전환 전에 빌드한 파일이다. [011 결과](../specs/011-iced-only/results.md)는 소스 전환 검증을 다룬다.

<details>
<summary>이전 버전의 설계와 검증 기록</summary>

아래 내용은 [전환 전 소스](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/docs/RELEASE.md) 기준입니다. 현재 빌드와 실행 방법은 [개발 안내](DEVELOPMENT.md)를 참고하세요.


**정식 설치본과 자동 업데이트는 공개 보류 상태다.** 첫 후보는 Windows 11 x64의 현재 사용자용 NSIS 설치 파일이다. 기본 절차는 로컬에 설치 후보와 시험 기록을 만든다. 업데이트 채널은 6절의 서명 빌드에서만 지정한다. 아래 설치 후보 빌드 명령은 외부 게시를 수행하지 않는다. [마지막 검증 범위](VERIFICATION.md)와 [임시 파일 정책](PRIVACY.md)을 함께 확인한다.

### Windows 미리보기

[공개 저장소의 시험판](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.1)은 `shell-iced`로 빌드한 휴대용 ZIP이다. 설치본, 업데이트 서명, `latest.json`은 포함하지 않는다. 코드 서명이 없으며 자동 업데이트가 꺼져 있다. [README](../README.md)는 해당 태그의 ZIP을 직접 가리킨다. 새 시험판을 올릴 때 링크와 파일 해시를 확인하고 버전 표기를 함께 갱신한다.

### 정식 설치본 공개 전 캡처 확인

[008 검증 절차](../specs/008-capture-modes/quickstart.md)와 [결과](../specs/008-capture-modes/results.md)를 첫 릴리즈 점검에 포함한다. 배포할 실행 파일에서 영역, 창, 모니터 한 대의 전체 화면과 혼합 추가 촬영을 모두 확인한다. 가려진 창의 내용, 다중 모니터 경계, 취소·권한 거절 후 원본 보존, 외부 수신을 확인하기 전에는 공개를 보류한다. 008은 Windows Iced 시험판에 먼저 적용한다. 기존 Tauri 설치본이나 다른 플랫폼에 이 시험판의 결과를 옮겨 적지 않는다.

## 소스 저장소와 배포처

공개 [yono92/snapperdrop](https://github.com/yono92/snapperdrop)에서 소스와 Windows 미리보기를 관리한다. 현재 `package:windows` 명령은 이 저장소에 설치 파일을 업로드하거나 릴리스를 만들지 않는다. 비공개 저장소만 허용하는 설치 후보 워크플로는 이 저장소에서 실행되지 않는다.

[005 배포 계약](../specs/005-auto-update/contracts/release.md)은 별도의 공개 배포 저장소에 설치 파일, 업데이트 서명, 해시, 버전 안내 파일만 올리는 방안을 다룬다. 운영용 저장소 생성과 공개에는 별도 결정이 필요하다. 아래 004 절차의 코드 서명과 [005 갱신 검증](../specs/005-auto-update/quickstart.md)을 따로 기록한다. 업데이트 키는 소스, 시험표, 설치 파일과 함께 보관하지 않는다.

## 1. 빌드 환경

| 항목 | 확인할 내용 |
| --- | --- |
| Windows | Windows 11 x64, Edge, WebView2 Evergreen Runtime |
| 프런트엔드 | Node.js 24와 npm. `.nvmrc`와 `package.json`을 기준으로 한다. |
| Rust | 1.94 이상 안정판, `x86_64-pc-windows-msvc` 호스트, Cargo와 Clippy |
| 네이티브 도구 | Visual Studio Installer의 C++ 데스크톱 개발, MSVC x64, Windows SDK 헤더·라이브러리·리소스 도구 |
| 서명 빌드 | Windows SDK의 SignTool, 현재 사용자가 접근할 수 있는 코드 서명 인증서와 키, 게시자의 타임스탬프 서비스 |

[Tauri 필수 구성](https://v2.tauri.app/start/prerequisites/)과 [Windows 설치 프로그램](https://v2.tauri.app/distribute/windows-installer/)을 참고한다. 의존성과 NSIS 도구, 오프라인 설치용 WebView2가 캐시에 없다면 빌드할 때 다운로드가 필요하다. 앱 실행이 오프라인에서도 가능한지는 설치본에서 별도로 확인한다.

프로젝트 루트에서 실행한다.

```powershell
node --version
npm.cmd --version
rustc -Vv
cargo --version
npm.cmd run doctor
npm.cmd run verify
```

`doctor`의 ‘필요’ 항목을 해결한다. 환경 진단에 쓰는 `vswhere.exe`와 `reg.exe`가 보이지 않으면 설치 경로와 프로세스 실행 권한도 확인한다. 잠금 파일의 부재는 최초 1회에 한해 다음 단계에서 처리할 수 있다.

## 2. 의존성 확정과 내부 시험용 빌드

```powershell
npm.cmd run package:windows -- --prepare-locks
```

1. `package-lock.json`과 `src-tauri/Cargo.lock` 중 없는 파일만 정식 패키지 관리자로 만든다. 검사 도구가 두 파일의 앱 버전과 npm 직접 의존성의 선언·해석 버전을 대조한다. Cargo는 `--locked`로 시험한다. 생성된 직접·전이 의존성의 버전, 출처와 라이선스를 검토하고 두 파일을 소스와 함께 버전 관리한다. 재빌드 시 같은 파일을 사용한다.
2. `npm ci`로 의존성을 설치한 뒤 Vitest, Svelte 타입 검사, Vite 빌드, 메모리 DOM과 별도 브라우저 시험을 진행한다. Playwright는 기본으로 설치된 Edge를 사용한다. Chrome을 검증할 경우 `$env:SNAPPER_BROWSER = 'chrome'`으로 선택한다.
3. 명령과 권한 대조, UI 시험 코드 분리, 잠금 모드 Rust 시험과 Clippy를 실행한다. 네이티브 시험은 운영체제에서 실제로 마우스를 끌어 파일을 주고받는 절차와 구분한다.
4. Tauri가 x64 NSIS 설치 파일을 만든다. 두 잠금 파일의 변경, 이전 설치 파일 재사용, 앱 실행 파일에 남은 개발용 PNG, 서명 상태를 점검한다.
5. 빌드마다 새 폴더를 만든다. 자동 검사만 필요하면 `--checks-only`를 사용한다. 자동 검사 도중 오류가 발생하면 원인을 해결하고 해당 단계부터 다시 확인한다. 새 환경에서 다시 빌드할 때는 아래와 같이 잠금 파일 준비 옵션을 뺀다.

```powershell
npm.cmd run package:windows -- --checks-only
npm.cmd run package:windows
```

`artifacts/windows-0.1.0-<UTC 시각>/`에 다음 파일이 함께 있어야 한다.

| 파일 | 역할 |
| --- | --- |
| `SnapperDrop_0.1.0_x64-setup.exe` | 해당 버전 설치 파일 |
| `snapperdrop.exe` | NSIS가 담은 앱을 대조할 비공개 검증용 사본 |
| `SHA256SUMS.txt` | 설치 파일 전체 SHA-256 |
| `candidate.json` | 앱·설치 파일 및 잠금 파일 해시, 바이트 크기, 버전, 빌드 시각, 서명 판정 |
| `acceptance.json` | 동일한 버전과 해시에 대한 001~004 및 007의 미작성 실기기 시험표 |

[Tauri 번들러](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle.rs#L158-L224)는 패키징 뒤 작업 폴더의 실행 파일을 복원할 수 있다. [NSIS에 포함되기 직전](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi#L407-L414)에 [빌드 훅](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/windows/record-app.nsh)으로 실제 입력 파일을 한 번만 보관한다. [`!execute`](https://nsis.sourceforge.io/Docs/Chapter5.html)는 컴파일할 때 실행된다. 설치할 PC에는 Node.js가 필요하지 않다. 앱 해시·서명·시료 검사는 이 사본을 대상으로 한다. 사본과 승인 자료는 공개 목록에서 제외한다.

빌드가 출력한 실제 폴더를 지정한다. 해시 검사는 동일한 바이트를 받았는지 확인하는 데 쓴다. 게시자 신원은 다음 단계에서 별도로 검증한다.

```powershell
$candidate = 'artifacts/windows-0.1.0-실제시각'
npm.cmd run verify:windows -- $candidate --internal
Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $candidate 'SnapperDrop_0.1.0_x64-setup.exe')
```

## 3. 서명된 후보 생성

[Windows 서명 설정](https://v2.tauri.app/distribute/sign/windows/)을 확인한다. 아래 JSON에서 인증서 지문과 HTTPS 타임스탬프 주소를 실제 값으로 바꾼다. 파일은 저장소 밖에 두거나 `*.signing.local.json`으로 관리한다. 개인 키, 인증서 비밀번호, 비밀 정보가 포함된 주소는 넣지 않는다.

```json
{
  "bundle": {
    "windows": {
      "certificateThumbprint": "<인증서 지문 40자리 16진수>",
      "digestAlgorithm": "sha256",
      "timestampUrl": "https://timestamp.example.invalid/rfc3161",
      "tsp": true
    }
  }
}
```

```powershell
$env:SNAPPER_SIGN_CONFIG = 'C:\release\snapperdrop.signing.local.json'
npm.cmd run package:windows -- --require-signature
```

도구는 [Tauri 서명 구현](https://github.com/tauri-apps/tauri/blob/tauri-v2.13.1/crates/tauri-bundler/src/bundle/windows/sign.rs)의 RFC 3161 모드로 타임스탬프를 요청한다. [SignTool](https://learn.microsoft.com/en-us/dotnet/framework/tools/signtool-exe)과 [Authenticode 서명 객체](https://learn.microsoft.com/en-us/dotnet/api/system.management.automation.signature)의 게시자 및 시각 인증서를 대조한다. 앱과 설치 파일 모두 `Valid`여야 서명 후보가 된다. 서명 설정 없이 만든 후보는 내부 시험에만 사용한다. 서명하거나 다시 빌드해 파일이 달라졌다면 새 후보의 결과표를 작성한다.

## 4. 실기기 확인

새 Windows 테스트 계정을 사용한다. 제공된 합성 시료나 아래의 기준 패턴만 촬영한다. 파일명과 경로, 사용자 화면, 개인 식별 정보는 기록하지 않는다.

| 시험 | 통과 조건 |
| --- | --- |
| 설치 | 현재 사용자로 설치하고 한글과 공백이 있는 경로, 네트워크가 없는 상태, 재실행을 확인한다. 설치된 `snapperdrop.exe`의 SHA-256을 `candidate.json`의 `appSha256`과 비교한다. |
| [001 전달](../specs/001-native-file-drag/quickstart.md) | 바탕화면·탐색기·브라우저 각각 10/10. 취소·거부·실패 후 재시도, 1·3·5장 구분과 지연 읽기를 확인한다. 디버그 시료 시험과 설치본의 실제 사진 전달을 구분한다. |
| [002 촬영](../specs/002-region-capture/quickstart.md) | 브라우저 확대 100%에서 [패턴](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/region/index.html)을 찍고 100·125·150% 배율마다 10회 비교한다. 자체 창 혼입과 경계 오차가 없어야 한다. 권한, 모니터 변경, 취소도 재현한다. |
| [003 보관](../specs/003-card-history/quickstart.md) | 6초 접기와 조작 중 유지, 재호출 5회, 원본 크기 복사, 중간 사진 제거, 작업 수와 10분 만료, 899초 첫 읽기를 확인한다. |
| [004 실행](../specs/004-desktop-release/quickstart.md) | 실행 중 재호출 10회에서 프로세스 하나와 같은 묶음을 유지한다. 각 실행 경로에서 두 동작을 각각 5회씩 확인한다. 메뉴 부재와 키 충돌을 따로 시험한다. |
| [007 편집](../specs/007-photo-tools/quickstart.md) | 가림 5종과 입력·취소 5종, 양방향 합치기 6건, 결과 복사·드롭과 원본 복귀, 두 세대의 899초 첫 읽기, 실패·위조 5종을 시험한다. 원본과 결과에는 각각 다른 기준 이미지를 쓴다. |
| 종료·제거 | 첨부가 끝나면 종료 후 다시 열어 최근 작업이 비었는지 확인한다. 유예 종료 후 잔여 파일을 확인한다. Windows 설정 → 앱 → 설치된 앱에서 제거하고 시작 메뉴·실행 파일·트레이 정리와 수신 파일 보존을 확인한다. |

`acceptance.json`에 `testedUtc`를 UTC ISO 8601 형식으로 쓰고, 환경별 버전과 화면 배율을 기록한다. 항목별 `passed`와 `failed`에는 실제 횟수만 적는다. `evidence`에 해당 결과 문서의 위치와 요약을 적는다. 여러 조건을 한 행에 다룰 때는 세부 횟수를 증거에 구분한다. 미시험은 `null`로 둔다. 오류가 난 시도도 남긴다. 실패 원인 수정 후 새 후보를 만들어 재검증한다.

```powershell
$candidate = 'artifacts/windows-0.1.0-서명후보의실제시각'
npm.cmd run verify:windows -- $candidate
```

이 검사는 서명, 기록 형식, 버전과 최소 횟수를 대조한다. 증거의 내용은 별도로 검토한다. 제품명·상표, 배포 주체, 의존성 고지와 재배포 조건, 사용자 안내, 이전 검증본 복구 경로를 확인한 후 공개를 결정한다. 첫 버전에서 문제가 발생하면 배포를 중단하고 동일 버전 덮어쓰기 대신 수정 버전으로 검증한다. 자동 다운그레이드는 꺼져 있다.

## 5. 다른 운영체제

- **macOS**는 app과 DMG 설정이 있다. 화면 기록 권한, 혼합 배율, Finder와 브라우저, 메뉴 막대 및 재실행을 실측한다. 투명 선택 창에 `macos-private-api`를 사용한다. [Tauri의 macOS 설정](https://v2.tauri.app/reference/config/#macosprivateapi)과 서명·공증, 배포 경로의 제약을 확인한다.
- **Linux X11**은 Xfce·Thunar를 먼저 시험한다. **Wayland**는 GNOME·Files와 KDE Plasma·Dolphin을 별개로 기록한다. 포털의 영역 지정 지원과 전역 키를 따로 확인한다. 파일을 받지 않는 바탕화면에서는 폴더 사용을 안내한다. 설치본의 두 실행기 동작과 트레이 부재 상황도 검증한다.
- Linux에서는 `src-tauri`에서 `cargo tree --locked -i gtk`와 `cargo tree --locked -e features -i ashpd`를 실행한다. Tauri와 drag의 GTK 0.19 일치, xcap과 앱의 ashpd 런타임, 스크린샷·전역 키 기능을 확인한다. 실제 수신 시험이 없는 환경은 지원 목록에서 제외한다.

## 6. 005 채널과 서명 빌드

[수동 검사용 워크플로](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/.github/workflows/update-candidate.yml)는 비공개 소스에서만 실행한다. 체크아웃한 버전과 같은 세 자리 버전을 입력한다. 두 잠금 파일이 모두 필요하다. 이 작업에는 배포 키와 쓰기 권한이 없다. 성공해도 서명 없는 내부 후보만 3일간 보관한다. 담당자는 검토한 소스와 잠금 파일로 별도 서명 환경에서 최종 후보를 만들고 그 바이트에 대해 모든 실측을 한다.

[채널 파일](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/update-channels.json)의 `test`와 `production`은 현재 모두 `null`이다. 검토가 끝난 채널만 다음 세 필드로 교체한다. 채널이 없는 일반 빌드나 지원하지 않는 설치 형식에서는 확인 메뉴를 표시하지 않는다.

| 필드 | 허용 값 |
| --- | --- |
| `endpoint` | 승인된 HTTPS 원점에 `/<소유자>/<배포저장소>/releases/latest/download/latest.json`을 붙인 고정 주소. 운영은 GitHub의 공개 배포 전용 저장소, 시험은 GitHub와 분리한 도메인이다. |
| `pubkey` | Tauri CLI로 생성한 해당 채널의 공개 키 본문. 시험과 운영은 서로 다른 키를 사용한다. |
| `publisher` | 004에서 승인한 Windows 코드 서명 인증서의 지문 40자리 소문자 16진수. 업데이트 키와 별개다. |

1. 의존성 설치와 키 없는 검사를 끝낸다. 버전은 `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`과 두 잠금 파일에 일치시킨다.
2. 004의 `SNAPPER_SIGN_CONFIG`와 UTF-8 평문 변경 요약 파일을 가리키는 `SNAPPER_RELEASE_NOTES`를 설정한다. 요약은 공백 정리 후 1~2,000자이며 링크·토큰·내부 경로를 넣지 않는다.
3. 신뢰한 서명 환경에서만 [Tauri 서명 설정](https://v2.tauri.app/plugin/updater/)에 따라 `TAURI_SIGNING_PRIVATE_KEY`와 필요한 경우 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`를 주입한다. 비밀은 명령 이력과 저장소에 남기지 않는다. 아래 명령 중 해당 채널 하나를 실행한다. Node 실행기는 개인 키를 읽은 뒤 자식 환경에서 제거하고 최종 `tauri bundle` 단계에만 넘긴다. 실행 후 상위 환경에서도 제거한다.

```powershell
npm.cmd run package:windows -- --updates=test --require-signature
# 운영 서명 환경에서는 위 명령 대신 다음 명령을 사용한다.
npm.cmd run package:windows -- --updates=production --require-signature
```

후보 폴더에 설치본과 `.sig`, `latest.json`, `SHA256SUMS.txt`, 내부 대조용 실행 파일, 후보 정보와 빈 실측표 두 개가 생성된다. 앱과 설치본의 게시자·시각 인증, 업데이트 파일과 서명된 버전·이름을 대조하고 준비 이력을 자동 기록한다. 동일 버전 재준비는 차단된다. 이력은 기본 `artifacts/release-ledger` 또는 `SNAPPER_RELEASE_LEDGER`가 지정한 비공개 보관소에 저장한다. 실제 운영에서는 담당자별 접근 통제와 백업을 적용한 단일 이력을 사용한다. 로컬 해시 연결만으로 이력 삭제나 담당자 신원을 증명할 수 없다.

## 7. 시험 원점과 증거

[005 실측 절차](../specs/005-auto-update/quickstart.md)대로 별도 Windows 계정을 준비한다. 시험 도메인이 격리된 시험 장비의 루프백을 가리키고 해당 호스트의 인증서를 신뢰할 수 있어야 한다. `SNAPPER_TEST_CERT`와 `SNAPPER_TEST_TLS_KEY`는 시험용 PEM 인증서와 키의 위치다. [시험 서버](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/release/update-feed.mjs)는 지시한 경우에만 `127.0.0.1:443`을 사용한다. 인증서 검증을 끄거나 시스템 설정을 변경하지 않는다.

```powershell
npm.cmd run update:feed -- $candidate normal
```

- `same`, `older`, `prerelease`, `other-target`은 0.1.0에서 제안하지 않아야 한다. `offline`, `timeout`, `missing`, `malformed`는 조회 실패다.
- `corrupt`, `unsigned`, `untrusted`, `interrupted`로 파일·서명·전송 실패를 확인한다. 다운로드 후 서버를 `changed` 또는 `withdrawn`으로 재실행하면 설치 직전 검사가 차단해야 한다. 각 실행을 마칠 때 시험 서버를 종료한다.
- 운영 후보를 시험 원점에서 확인할 경우 동일한 설치 파일을 다른 비공개 폴더에 **파일명 그대로** 복사한다. [서명 명령](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-cli/src/signer/sign.rs) `tauri signer sign --app-version <대상 버전> <복사본>`으로 시험 키 서명을 만들고 `SNAPPER_TEST_SIGNATURE`에 그 파일 경로를 지정한다. 서버는 원본 운영 서명과 별도 시험 서명을 같은 바이트에 대조한다. 시험용 이전 설치본으로 수신한다. 원래 운영 서명·배포 정보는 변경하지 않는다. 이 시험은 운영 배포처에서 실제로 갱신한 증거와 구분한다.
- `acceptance.json`에는 001~004와 007, `update-acceptance.json`에는 005 실측을 기록한다. 최초 쌍은 0.1.0과 0.1.1이다. 각각 상대 버전·해시·환경·시각·성공/실패 수와 독립 3회 증거를 채운다. 첫 읽기는 매회 899초다. 미시험 칸을 채우기 위해 예시 값을 사용하지 않는다.

## 8. 승인과 철회

담당자는 `$candidate`를 실제 서명 후보 폴더로 지정한다. 공개 시점까지 동일한 소스, 두 잠금 파일, 채널 설정과 `SNAPPER_SIGN_CONFIG`가 필요하다. 다음 명령을 단계마다 별도로 수행한다.

```powershell
npm.cmd run update:release -- verify $candidate
npm.cmd run update:release -- form $candidate approved
# 담당자가 decision-approved.json의 reviewer, decidedUtc, evidence를 기록한 뒤 실행한다.
npm.cmd run update:release -- approve $candidate (Join-Path $candidate 'decision-approved.json')
npm.cmd run update:release -- stage $candidate
```

`decidedUtc`는 직전 기록 시각부터 현재까지의 실제 UTC 시각이다. `evidence`에는 비공개 검토 기록의 식별값을 쓴다. 결정문은 기존 파일을 덮어쓰지 않는다. `stage`는 승인과 실측표 해시를 재확인하고 `artifacts/outbox/<채널>/v<버전>`에 네 파일만 선별한다. 시험 채널과 `.pending-` 임시 폴더는 공개하지 않는다.

공개는 별도 권한자가 [배포 계약](../specs/005-auto-update/contracts/release.md)에 따라 진행한다. `form`에 아래 상태를 지정하고 담당자가 해당 서식을 작성한 뒤 `update:release -- <명령> <후보> <결정문 경로>`로 실제 결과만 기록한다.

| 상태 | 명령 | 조건 |
| --- | --- | --- |
| `rejected` | `reject` | 준비 또는 검증 단계에서 탈락 |
| `published` | `record-published` | 승인 후 실제 게시와 네 파일 대조 완료 |
| `withdrawn` | `record-withdrawn` | 공개 승인을 취소하거나 실제 릴리스를 회수한 뒤 기록 |

이 명령들은 외부 상태를 바꾸지 않는다. 철회 시 배포 담당자가 실제 자산과 최신 지정부터 회수하고 정상 버전이나 중단 안내를 확인한다. 이미 선별한 파일도 이후 공개하지 않는다. 수정본은 새 번호로 다시 검사한다. [사용자 복구 안내](RECOVERY.md)를 앱 밖에 함께 제공한다.

</details>
