# SnapperDrop 기술 설계서

## 현재 구조

[Cargo 패키지](../Cargo.toml) 하나가 [실행 인자](../src/domain/launch.rs)를 해석하고 [Iced 앱](../src/iced_ui/mod.rs)을 시작한다. [플랫폼 진입점](../src/platform/native/mod.rs)이 실행 요청, 전역 단축키와 메뉴 입력을 공통 동작으로 전달한다. Windows는 메시지 루프와 별도 트레이 창을 유지한다.

| 경계 | 역할 |
| --- | --- |
| [Iced 화면](../src/iced_ui/) | 카드, 편집, 단축키 입력, 임시 메뉴와 작업 완료 처리 |
| [플랫폼](../src/platform/) | 사용자가 확정한 대상 캡처, 단축키, 메뉴, 클립보드와 파일 드래그 |
| [앱](../src/app/core.rs)과 [도메인](../src/domain/) | 활성 작업, 사진 선택, 편집 결과, 드래그 중복 방지와 파일 보존 기한 |
| [저장소](../src/storage/) | PNG 쓰기, 축소본, 합성, 드래그용 복사본과 정리 |

메뉴에서 새 캡처를 요청하면 메뉴와 카드가 닫힌 뒤 선택기를 연다. 촬영 대상을 검증하지 못하면 기존 작업을 보존한다. [공통 원칙](PRINCIPLES.md) · [실행 계약](../specs/013-platform-separation/contracts/desktop.md)

[Unix 공통 코드](../src/platform/native/unix.rs)는 단일 실행 잠금과 사용자별 소켓, 임시 폴더와 PNG 입력 검사를 담당한다. [macOS](../specs/014-macos-native/contracts/macos.md)는 메뉴 막대와 AppKit 드래그를 창 스레드에서 처리한다. [Linux](../specs/015-linux-native/contracts/linux.md)는 X11과 Wayland의 선택기, 단축키 및 전달 방식을 구분한다. 운영체제별 선택과 파일 처리는 [백그라운드 작업](../src/iced_ui/work.rs)에서 실행하고 화면은 현재 요청의 결과만 반영한다.

[업데이트](../src/updates/mod.rs)는 대상별로 서명 메시지, 피드, 다운로드 이름을 결정한다. [배포 도구](../tools/release/main.rs)도 동일한 채널 정의와 ZIP 검사를 사용한다. [016 검증 기록](../specs/016-desktop-release/results.md)

<details>
<summary>이전 버전의 설계와 검증 기록</summary>

아래 내용은 [전환 전 소스](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/docs/ARCHITECTURE.md) 기준입니다. 현재 빌드와 실행 방법은 [개발 안내](DEVELOPMENT.md)를 참고하세요.


**v0.1 · 2026-12-30**　기준 문서 `docs/PRD.md` · Windows 11 / macOS / Linux X11·Wayland  
**설계 상태**　001~005와 007의 코드와 계약을 반영했다. 006은 Windows 시험 카드 검증 단계다. 파일 보관 유예값은 실측 전 시험 기준이다. [검증 현황](VERIFICATION.md)과 [설치 후보 절차](RELEASE.md)에서 확인한다.

## 1. 구현할 경험

영역을 찍으면 원본 PNG가 준비된 작은 카드가 나타난다. 사진을 잡으면 한 장을, 등껍질을 잡으면 지금 펼친 묶음 전체를 파일로 건넨다. 폴더에 놓은 뒤 같은 사진을 다시 꺼내 웹페이지에 첨부할 수 있다.

**첫 검증 단위**는 `specs/001-native-file-drag/`다. 테스트 이미지를 준비해 실제 파일 수신을 먼저 검증한다. 이후 입력만 영역 캡처로 바꾼다. 이 단계에서 전역 단축키·캡처 권한·카드 위치 문제가 드래그 실패 원인과 뒤섞이지 않게 한다.

| 결정 | 이유 | 확인 방법 |
| --- | --- | --- |
| Rust가 원본과 작업 상태를 소유한다 | 화면 재생성 중에도 파일 경로와 작업이 유지된다 | 카드 창 재연결 후 스냅샷을 다시 읽는다 |
| 카드가 보이기 전에 전달용 파일을 준비한다 | 드래그 시작 시 디스크에 쓰거나 인코딩을 기다릴 필요가 없다 | 포인터를 누르자마자 끌고 처리 순서를 확인한다 |
| 드래그는 운영체제의 파일 복사로 시작한다 | 탐색기, Finder, Linux 파일 관리자, 웹 입력이 실제 PNG를 받아야 한다 | 받은 파일의 크기와 내용을 직접 비교한다 |
| 기록과 전달 사본의 수명을 분리한다 | 브라우저는 나중에 파일을 읽을 수 있다 | 최근 목록에서 사라진 뒤에도 읽고 정리 시점을 시험한다 |

## 2. 구성과 의존 방향

```text
단축키 · 트레이 · 앱 실행기 ───────┐
Svelte 5 카드 / 선택 창 ── IPC ──┤
                                ▼
                      Tauri 2 명령·이벤트
                                │
                Rust 작업 조정기 + 상태 저장소
                  │             │            │
           캡처 어댑터       PNG 저장소    드래그 어댑터
           xcap / ashpd   image / tempfile   drag
                  │                         │
             운영체제 선택 UI          파일 관리자 · 브라우저
```

기본 작업은 단일 앱 프로세스 안에서 처리한다. Tauri의 웹뷰에는 번들에 포함한 화면만 연다. 기본 기능에는 계정, 외부 서버, 영구 기록 DB가 필요 없다.

### 파일 배치와 책임

`src/`와 `src-tauri/`를 같은 프로젝트 루트에 둔다.

| 경로 | 책임과 경계 |
| --- | --- |
| `src/main.ts`, `src/App.svelte`, `src/lib/card/` | 창 역할별 화면 선택. `CaptureCard`는 사진·조작부를 분리하고 `BundleHandle`은 두 장 이상에서만 노출한다. |
| `src/lib/selection/`, `src/lib/recent/` | 영역 사각형과 취소 입력, 최근 작업 선택. 재호출 시 최신 작업만 펼친다. |
| `src/lib/ipc/`, `src/lib/state/` | TypeScript 요청·응답 타입, `invoke`와 이벤트 구독, 화면 상태 동기화. 썸네일 URL은 교체·해제 시 폐기한다. |
| `src-tauri/src/lib.rs`, `commands.rs` | 플러그인 등록, 허용 명령, 창 신원 검증, 오류 변환. UI에서 파일 경로를 받지 않는다. |
| `src-tauri/src/domain/` | 작업·사진·시도 ID, 선택 규칙, 보관·만료 계산. Tauri에 의존하지 않아 가짜 시계로 시험할 수 있다. |
| `src-tauri/src/app/` | 새 작업·추가 촬영·파일 전달을 조정한다. `tauri::State`에서 현재 상태와 처리 중인 요청을 관리한다. |
| `src-tauri/src/storage/` | PNG 생성, 축소, 임시 폴더 소유권과 정리. 시스템이 반환한 원본 경로는 삭제 목록에 넣지 않는다. |
| `src-tauri/src/platform/` | 캡처·드래그·웹뷰 이동 제한·트레이·단축키를 OS별로 연결한다. Linux는 실행 중 세션과 포털 기능도 확인한다. 창 배치는 `app/mod.rs`, 클립보드 쓰기는 `commands.rs`가 맡는다. |
| `src-tauri/capabilities/`, `build.rs` | 창별 권한과 앱 명령 목록을 정의한다. |
| `tests/` | 합성 시료 및 로컬 파일 수신 페이지, 수동 시험 절차. 실제 사용자 캡처는 저장소에 넣지 않는다. |

도메인은 순수 규칙, 앱 계층은 상태 전이, 플랫폼 계층은 외부 호출을 담당한다. 디버그 전용 `Store::fixtures`와 실제 촬영용 `Store::captured`가 같은 파일 게시 절차를 쓴다. 테스트용 웹 진입점은 `tests/ui/harness.ts`로 분리한다.

### 구현 기준 버전

| 범위 | 기준 |
| --- | --- |
| UI | Svelte 5, TypeScript, Vite, 기본 CSS와 Svelte 전환 효과, `@tauri-apps/api` 2 |
| 호스트 | Rust, Tauri 2.13.1, 내장 `tray-icon` |
| 촬영과 PNG | `xcap` 0.11.0, Linux `ashpd` 0.14.3, `image` 0.25.10, `tempfile` 3.27.0 |
| 외부 전달 | `drag` 2.2.0을 Rust에서 직접 사용. JS 드래그 플러그인 중복 설치 없이 처리한다. |
| 공식 플러그인 | `tauri-plugin-single-instance` 2.5.5, `tauri-plugin-global-shortcut` 2.4.1, `tauri-plugin-clipboard-manager` 2.5.0 |
| 시험 | Rust 단위 테스트, Vitest, Tauri `mockIPC`, 환경별 수신 시험 |

첫 PoC에는 파일 전달에 필요한 의존성부터 넣는다. 실제 해석 버전은 `Cargo.lock`과 프런트엔드 잠금 파일에 기록한다. Linux에서 Tauri와 drag의 `gtk` 0.19 계열 일치 여부를 확인한다. 캡처를 붙일 때는 `cargo tree -e features -i ashpd`로 비동기 런타임과 `screenshot`·`global_shortcuts` 기능 조합을 검토한다.

## 3. 데이터 모델과 상태

| Rust 내부 객체 | 주요 필드 | 불변 조건 |
| --- | --- | --- |
| `Job`, `Work` | id, revision, photos, expiresAt, expires | 작업 간 순서와 만료는 성공한 촬영 때만 갱신한다. 제거도 revision을 올린다. 표시용 시각과 내부 단조 시계를 분리한다. |
| `Photo`, `Stored` | id, widthPx, heightPx, pngRef, thumbnail, preview, stamp | 작업 안의 같은 인덱스가 같은 사진이다. 실제 경로와 파일 확인 정보는 저장소만 안다. |
| `Session`, `Operation::Capture` | id, count, sender, mode, preparing | 모니터별 창 이름과 요청 번호를 확인한다. 추가 촬영 모드에 부모 작업 ID와 revision이 있다. |
| `Operation::Drag` | 예약 번호, jobId, indices, active | 한 번에 한 시도만 활성화한다. 검증한 순번을 고정하고 종료 콜백은 한 번만 반영한다. |
| `FileLease`, `Retained` | activeReaders, keepUntil, until | 사진에 대응하는 참조가 남았거나 유예 중이면 정리할 수 없다. |

카드 표시 상태(숨김·표시·상호작용)와 처리 상태(대기·영역 선택·준비·드래그)를 따로 둔다. Rust는 순서가 있는 `VecDeque`와 증가하는 상태 버전 `seq`를 관리한다. 웹뷰에는 화면 표시용 정보만 보낸다.

- **정상 촬영**　대기 → 영역 선택 → 준비 → 커밋 → 표시. PNG와 썸네일이 모두 준비될 때 한 번에 반영한다.
- **실패·취소**　새로 만든 임시 사본만 회수한다. 추가 촬영 중이었다면 이전 작업의 장수·순서·카드를 복원한다.
- **전달**　대기 → 선택 검증 → 파일 보존 시작 → 네이티브 드래그 → 결과 처리 → 대기. 취소·실패 때 카드를 유지한다. 드롭 후에도 최근 목록에 남긴다.
- **동시 입력**　영역 선택·준비·전달 중에는 충돌하는 두 번째 시작 요청에 `BUSY`를 반환한다. 같은 시도에 대한 늦은 콜백으로 새 카드가 닫히지 않아야 한다.

상태 잠금은 검증과 예약, 결과 반영에만 사용한다. PNG 인코딩·축소와 디스크 작업은 작업 스레드에서 실행한다. 포털을 기다리거나 OS의 드래그 루프에 들어갈 때 잠금을 보유하지 않는다. 창 핸들과 관련된 호출은 필요한 플랫폼에서 Tauri 메인 스레드로 보낸다.

## 4. UI와 Rust 사이의 계약

명령은 `snake_case`, JSON 필드는 `camelCase`로 통일한다. `card`와 `selection-*`은 역할이 다른 로컬 창이다. 호출 창은 Rust가 Tauri에서 읽는다. `AppManifest::commands`와 창별 capability로 허용 범위를 지정하고 핸들러에서 역할·요청 소유권을 다시 검사한다.

| 명령 | 호출 주체와 입력 | 결과 |
| --- | --- | --- |
| `get_snapshot` | 카드 | `{seq, activeJobId, jobs, busy}`. 작업마다 id·revision·사진 ID·크기·만료 정보만 반환한다. |
| `read_thumbnail` | 카드 · `{jobId, photoId}` | 해당 사진의 소속을 확인한 뒤 `tauri::ipc::Response`로 축소 PNG 바이트를 반환한다. |
| `begin_capture` | 카드 · `{mode: "new"}` 또는 `{mode: "append", jobId, revision}` | requestId를 반환한다. 단축키·트레이·실행기도 같은 Rust 로직을 호출한다. |
| `submit_region` / `cancel_region` | 할당된 선택 창 · requestId, 선택 시 로컬 논리 좌표 rect | 해당 세션만 종료한다. Wayland 포털 응답은 Rust에서 처리한다. |
| `start_drag` | 카드 · `{jobId, revision, kind, photoIds}` | 접수한 attemptId를 돌려주고 종료 결과는 별도 이벤트로 보낸다. |
| `copy_photo` | 카드 · `{jobId, revision, photoId}` | 명시적으로 선택한 한 장만 원본 크기로 디코딩해 `write_image`로 복사한다. |
| `show_recent` / `hide_card` | 카드 · 선택적 jobId / 입력 없음 | 최근 작업을 펼치거나 창만 닫는다. |
| `remove_photo` / `forget_job` | 카드 · jobId, revision, 제거할 때 photoId | 작업 버전을 갱신하고 마지막 사진을 빼면 기록에서 제거한다. |
| `card_ready` / `desktop_status` | 카드 · 입력 없음 | 초기화 요청을 한 번만 처리하거나 트레이·두 키·Wayland 상태를 반환한다. |
| `try_shortcut` / `quit_app` | 카드 · action 또는 입력 없음 | 충돌한 동작에 정해진 대체 키를 시도하거나 대기 상태에서 명시적으로 종료한다. |

### 드래그 요청 예시

```json
{
  "jobId": "j1",
  "revision": 3,
  "kind": "bundle",
  "photoIds": ["p1", "p2", "p3"]
}
```

사진 한 장은 `kind = single`과 해당 ID 하나를 보낸다. 묶음은 **현재 작업 전체와 동일한 순서**여야 한다. 입력 필드에 경로나 URI를 허용하지 않는다. 유효한 파일 전체를 확보한 뒤 Rust가 `DragItem::Files`와 `DragMode::Copy`로 전달한다. Svelte는 버튼 입력과 사진 자체의 기본 웹 드래그를 분리하고 실제 끌기 동작 한 번당 한 요청만 보낸다.

- `state-changed`에는 `seq`만 싣는다. 카드가 먼저 이벤트를 구독한 뒤 스냅샷을 읽는다. 오래된 스냅샷은 버리고 창을 다시 열 때는 재조회한다.
- `drag-finished`에는 `{attemptId, outcome, seq}`를 담는다. 종료 값은 `dropped`, `cancelled`, `failed`다. 초기 응답보다 콜백이 먼저 도착해도 새 상태를 되돌리지 않는다. 거부를 식별할 수 없는 경우에도 기록을 유지한다.
- `capture-finished`에는 `{requestId, outcome, seq}`와 실패 시 코드만 보낸다. 오류는 창에 맞게 번역한다. 이벤트 구독은 창이 소멸할 때 해제한다.

| 오류 | 화면과 상태 처리 |
| --- | --- |
| `BUSY`, `STALE_JOB` | 중복 실행을 멈추고 스냅샷을 다시 읽는다. |
| `INVALID_SELECTION`, `FILE_UNAVAILABLE` | 부분 전달을 막고 현재 카드를 유지한다. |
| `PIXEL_ALIGNMENT`, `DISPLAY_CHANGED` | 캡처 API가 표현할 수 없는 경계나 달라진 화면 구성을 감지하고 재선택을 안내한다. |
| `PERMISSION_DENIED`, `AREA_UNAVAILABLE` | 권한 안내와 기능 미지원을 구분한다. 대체 촬영은 하지 않는다. |
| `STORAGE_FAILED`, `DRAG_FAILED` | 실패한 작업만 정리하고 재시도 동작을 제공한다. |
| `FORBIDDEN` | 호출을 거부한다. 경로, 캡처 내용, OS 오류 원문을 화면이나 로그에 노출하지 않는다. |

## 5. 운영체제별 실행 경로

| 환경 | 캡처 | 실행과 카드 배치 | 수신 시험 |
| --- | --- | --- | --- |
| Windows 11 | 선택 창 + `xcap` | 전역 단축키·트레이, 포인터 옆 | 탐색기·바탕화면·브라우저 |
| macOS | 화면 기록 권한 확인 후 선택 창 + `xcap` | 전역 단축키·메뉴 막대, 포인터 옆 | Finder·데스크탑·브라우저 |
| Linux X11 | 선택 창 + `xcap` | 전역 단축키·트레이 메뉴·실행기 | Xfce의 Thunar·브라우저 |
| Linux Wayland | `ashpd` Screenshot 포털 | GlobalShortcuts 포털·실행기, 필요 시 시스템 배치 창 | GNOME Files와 KDE Dolphin 각각, 브라우저와 샌드박스 조합 |

**좌표**　한 모니터에 선택 창 하나를 배치하고 창이 속한 모니터의 배율과 물리 원점을 Rust가 보관한다. 선택 시작점과 끝점을 정규화한다. 로컬 논리 좌표를 배율로 곱한 다음 왼쪽·위쪽은 내림, 오른쪽·아래쪽은 올림한다. 모니터 경계 안으로 제한하고 빈 영역은 거부한다. 예를 들어 배율 1.5에서 로컬 (20, 40)부터 (220, 140)까지 선택하면 물리 (30, 60)부터 폭 300, 높이 150이다. `capture_region`에는 모니터 내부 좌표를 주고 카드 위치 계산에만 가상 화면 원점을 더한다. 모니터 구성이 바뀌면 재선택한다. 여러 화면을 가로지르는 선택은 초기 시험에서 한 화면으로 제한하고 합성은 별도 검토한다.

**장치 좌표**　Rust가 선택 창 초기화 시 해당 모니터의 물리 크기, 장치 좌표 범위와 배율을 제공한다. 화면은 웹뷰에서 반올림한 창 너비 대신 실제 픽셀 수로 경계를 제한한다. 웹뷰 확대가 적용돼 있으면 모니터의 논리 좌표로 환산하며 선택 도중 배율이 변하면 취소한다. Windows의 xcap은 물리 좌표를 받는다. macOS·X11에서 xcap이 논리 단위를 받으면 화면은 가능한 경계에 테두리를 맞춘다. Rust가 요청한 양 끝을 장치 좌표로 변환하고 다시 물리 좌표와 대조한다. 일치하지 않으면 범위를 확대하지 않고 촬영을 중단한다.

**촬영 순서**　기존 카드를 숨기고 선택을 시작한다. 선택 창이 실제로 사라진 뒤 촬영한다. 고정 지연만 믿지 않고 선택 테두리나 거북이가 사진에 남는지 시험한다. 카드가 잘리는 방향에서는 반대쪽을 택하고 작업 영역 안으로 제한한다.

**Wayland**　Screenshot 포털 v3에서 `AvailableTargets`에 Area가 있으면 해당 대상을 지정한다. 대화형 모드는 영역 선택을 보장하지 않으므로 실제로 영역만 선택할 수 있다고 확인한 구성에서 쓴다. 권한 거부나 미지원 때 전체 화면으로 자동 전환하지 않는다. 반환된 URI의 내용을 전용 폴더로 복사하고 시스템 원본을 보존한다.

**실행**　`single-instance`를 먼저 등록한다. 최초 실행과 재실행에서 `--capture`, `--recent` 두 동작을 같은 처리기로 연결한다. Linux에는 두 실행기 동작을 둔다. 전역 단축키의 충돌과 포털 거부는 각각 안내하고 기본 OS 단축키를 덮어쓰지 않는다.

## 6. 이미지 보관과 정리

| 수명 | 초기 정책 | 만료 처리 |
| --- | --- | --- |
| 카드 | 6초. 포인터·키보드·드래그 중 접기 보류 | 카드만 숨김 |
| 최근 작업 | 마지막 성공 촬영부터 10분, 최대 5작업 × 작업당 5장 | 새 조회에서 제외하고 참조를 해제. 재호출만으로 연장하지 않음 |
| 전달 사본 | 네이티브 호출 전에 확보. 드롭 후 **15분을 PoC 시험값**으로 설정 | 작업·활성 읽기·다른 드래그의 참조가 없고 마지막 유예도 끝난 경우만 제거 |

1. 앱 전용 루트 안에 추측하기 어려운 세션 폴더를 만든다. 새 PNG를 임시 이름으로 완성하고 검증한 뒤 고유한 이름으로 공개한다. 묶음 이름은 `SnapperDrop-<고유값>-01.png`부터 부여한다. 구성 변경으로 순번이 달라지면 새 경로를 준비하고 이미 전달된 경로는 유지한다.
2. 전체 해상도 RGBA 버퍼는 인코딩 후 해제한다. 메모리에는 메타데이터와 축소본을 유지한다. 3840×2160 RGBA 25장을 계속 들고 있으면 픽셀 데이터만 약 791 MiB다.
3. 취소·시작 실패는 해당 시도의 사용 참조만 해제한다. 이전 드롭으로 생긴 유예는 유지한다. 드롭 콜백과 업로드 완료를 구분한다. 동일 파일을 다시 전달하면 더 늦은 만료 시각을 적용한다.
4. 종료 시 화면과 최근 목록을 지운다. 아직 필요한 파일은 `TempDir` 소멸 시 사라지지 않도록 보관 폴더의 소유권을 명시적으로 유지한다. 실행 중에는 단조 시계를 사용한다. 앱 캐시의 `transfers-v1` 안에 임의 키와 잠금용 `.owner`, 파일별 메타데이터 `.owned-NN`, 회수 기한 `.holds`를 둔다. 재시작 때 잠금과 키를 확인한 세션에서만 미완성 `.writing` 경로를 열거해 제거한다. 비정상 종료로 기한이 없으면 15분을 한 번 더 둔다. 종료 중 유예가 끝난 파일은 다음 실행 때 정리한다. 기록은 복원하지 않는다.
5. 소유권과 경계를 확인할 수 없는 경로, 심볼릭 링크·재분석 지점은 건너뛴다. 외부 앱의 파일, 캡처 폴더, 드롭 목적지는 순회하거나 지우지 않는다. 디스크 부족 시 새 촬영만 중단한다. 제출까지 무기한 보존을 약속하지 않는다.

## 7. 기능별 개발 순서와 검증

[공통 원칙](PRINCIPLES.md)과 [제품 기획서](PRD.md)를 바탕으로 설계한다. `specs/<기능>/`에는 기능별 명세, 구현 계획, 작업 목록과 검증 기록을 둔다. 요구사항이 바뀌면 관련 계약과 시험을 함께 갱신한다.

| 순서 | 범위 | 다음 단계로 넘어갈 근거 |
| --- | --- | --- |
| 001 · 외부 파일 드래그 | 합성 PNG, 단일·묶음, 취소와 지연 읽기 | 목적지별 10회 전부 원본 일치. 취소 후 재시도, 1·3·5장 구분과 유예 시험 기록 |
| 002 · 영역 촬영 | 선택 창, 포털, 권한, 혼합 배율 | 선택 픽셀 일치, 자체 창 미포함, 거부·취소 시 기존 작업 보존 |
| 003 · 카드와 최근 작업 | 묶음 편집, 다시 열기, 복사, 정리 | 6초·10분 경계, 복사 버튼 외 클립보드 불변, 앱 종료 후 기록 없음 |
| 004 · 실행과 배포 검증 | 트레이, 단축키, 실행기, 패키징 | 설치본에서 환경별 실제 수신·재호출·권한·대체 동작 확인 |
| 005 · 자동 업데이트 | 선택형 버전 확인, 설치 승인, 재시작, 복구와 철회 | Windows 11 x64에서 두 설치본 간 갱신 3회, 899초 수신 확인과 실패 복구 |
| 006 · [Iced 전환 검토](../specs/006-iced-migration/plan.md) | 기존 Rust 작업·파일 규칙을 공유하는 별도 빌드 후보 | 다섯 환경의 실제 파일 전달, 두 대조군 대비 성능, 005 설치본 이전과 복구, 007 편집·합치기 회귀 |
| 007 · [사진 편집과 합치기](../specs/007-photo-tools/plan.md) | 사진 표시, 불투명 가리기, 순서대로 합치기와 원본 복귀 | 가림 안팎과 여백 픽셀 대조, 한 장만 전달, 두 세대의 899초 첫 읽기 |

현재 앱의 설치 검증은 [004](../specs/004-desktop-release/results.md)에서 관리한다. 001~004의 구현은 카드 명령 13개와 선택 창 명령 2개를 허용한다. 카드 창은 상태 등록 후 직접 만들고 선택 창과 함께 앱 시작 문서 이외의 이동과 팝업을 거부한다. 실기기는 Windows부터 시작해 macOS, X11, Wayland 두 데스크톱의 결과를 따로 기록한다. 미시험 환경은 지원 확정 목록에서 제외한다.

### 005 업데이트 경계

[005 설계](../specs/005-auto-update/plan.md)에 따라 Rust가 버전 조회·다운로드·검증·설치 상태를 소유한다. Windows 전용 [updates 권한](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/capabilities/updates.json)에 [카드 명령 6개](../specs/005-auto-update/contracts/ipc.md)를 두었다. 선택 창 권한과 웹뷰의 외부 연결 제한은 그대로 유지한다. 화면에서 경로나 URL을 입력받지 않는다.

빌드 시 한 채널의 고정 설정을 포함하고 실행 시 NSIS 형식과 플러그인 설정을 대조한다. 승인된 채널이 없으면 업데이트 서비스를 만들지 않는다. Rust가 HTTPS 응답과 이동 주소를 제한하고 설치 파일을 메모리에서 검증한다. 설치 직전에 배포 정보와 서명된 버전·파일명을 다시 대조한다. [공개 후보 도구](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/scripts/update-release.mjs)는 담당자 승인 기록을 확인해 네 파일을 로컬에서만 선별한다.

설치 승인과 촬영·전달 시작은 같은 작업 상태에서 결정한다. 승인 후 최신 배포 상태를 확인하는 동안 작업이 새로 시작되면 승인을 무효화한다. 설치기 실행 전에는 전달 사본의 유예 기한과 [재시작 표식](../specs/005-auto-update/data-model.md)을 보존한다. 버전 확인 설정과 설치 결과는 최근 캡처 목록과 분리한다.

### 006 전환 제안의 범위

[006](../specs/006-iced-migration/spec.md)은 현행 Tauri 호스트와 창 관리만 개선한 Tauri 호스트를 각각 Iced 후보와 비교한다. 후보에서는 [창 역할과 입력 검증](../specs/006-iced-migration/contracts/desktop.md)을 Rust 내부에서 유지한다. [설치본 이전](../specs/006-iced-migration/contracts/upgrade.md)까지 실측하고 별도 채택 결정을 내리기 전에는 기존 기술 기준과 기본 빌드를 유지한다.

기본 `shell-tauri`와 시험용 `shell-iced`는 동시에 선택할 수 없다. 두 빌드 모두 `app/core.rs`의 전달 예약, `domain/`의 작업 버전·유예 검증, `storage/`의 원본·결과 저장을 사용한다. [일곱 기능의 이전 범위](../specs/006-iced-migration/plan.md#기능별-이전-범위)와 [실측 결과](../specs/006-iced-migration/results.md)를 구분한다.

Windows Iced 시험판의 `platform/native/desktop.rs`는 같은 로그인 세션의 중복 실행 요청, 트레이와 단축키를 처리한다. `iced_ui/mod.rs`는 닫힌 카드의 화면 자원을 비우고 최근 작업을 유지한다. 개발용 `--fixtures` 모드는 상주 서비스와 실촬영에서 분리한다.

`platform/native/selection.rs`는 카드가 닫히면 모니터별 Win32 선택 창을 연다. [008](../specs/008-capture-modes/contracts/selection.md)에서 영역, 창, 모니터 한 대의 전체 화면을 선택할 수 있게 확장했다. 선택 창을 모두 닫고 화면 구성과 합성 완료를 확인한 뒤에만 촬영한다. 취소와 화면 변경으로 작업이 중단되면 기존 묶음을 유지한다.

`iced_ui/work.rs`는 PNG 준비·명시한 한 장 복사·삭제·결과 제작을 백그라운드에서 실행한다. `iced_ui/editor.rs`는 축소본으로 미리보기를 만들고 작업 ID와 버전, 원본 좌표로 확정한다. 원본에 가림과 화살표를 적용하는 처리와 가로·세로 합치기는 기존 공통 코드가 맡는다. 결과 확정 후에는 확인을 거쳐 원본으로 돌아가기 전까지 결과 한 장만 전달한다.

### 007 사진 편집과 합치기

카드의 [편집 화면](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src/lib/editor/Editor.svelte)은 도형과 실행 취소 이력만 관리한다. 미리보기에서 원본 픽셀 경계로 환산한 초안을 [`compose_photo`](../specs/007-photo-tools/contracts/ipc.md)로 보낸다. `restore_photos`는 사용자의 노출 확인을 요구한다. 현재 허용한 명령은 공통 카드 15개, 선택 창 2개, Windows 카드 전용 갱신 6개로 총 23개다.

Rust의 [도메인](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/domain/composition.rs)은 활성 작업 버전과 사진 ID, 입력 순서, 도형 32개 한도와 면적을 검증한다. 가로는 위쪽, 세로는 왼쪽을 맞춘다. 원본을 늘리거나 자르지 않는다. 결과 한 변은 최대 32,768픽셀, 전체는 4,800만 픽셀까지다. [저장 계층](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/storage/composition.rs)은 파일 상태를 대조하고 잠금을 놓은 상태에서 원본을 읽어 새 PNG를 만든다. 초안에는 파일 경로와 PNG 바이트를 넣지 않는다.

결과를 반영하기 전 예약과 만료를 다시 확인한다. 성공하면 같은 작업에 원본 한 세대만 숨겨 보관하고 결과 한 장에 새 사진 ID를 발급한다. 편집과 복귀로 작업 수나 만료 시점이 바뀌지 않는다. 전달한 각 세대의 유예는 복귀·삭제·앱 종료·갱신 시에도 지킨다. [자료 제약과 상태 전이](../specs/007-photo-tools/data-model.md)에서 예외를 정의한다.

### 008 캡처 모드

Windows Iced의 [선택기](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/platform/native/selection.rs)는 촬영 요청마다 `Area`로 시작한다. 입력층을 도구 모음과 선택 윤곽 아래에 둬서 표시가 투명한 부분도 클릭을 받는다. 화면 위 도구의 크기와 클릭 영역은 같은 배율로 계산한다. Tab을 누르면 도구 모음이 가리던 부분을 선택할 수 있다.

영역과 전체는 선택한 모니터 안의 실제 픽셀을 `Screen::read`로 읽는다. [창 판별](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/platform/native/selection/window.rs)은 표시 중인 최상위 창의 소속과 경계를 대조한다. [창 캡처](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/platform/native/selection/frame.rs)는 해당 창으로만 세션을 열어 한 프레임을 읽는다. 프레임 대기는 최대 3초다. 창 한 변은 16,384픽셀, 총 크기는 4,800만 픽셀까지 검사한다. 창 캡처 실패를 영역이나 전체 촬영으로 대체하지 않는다.

카드가 닫히고 다음 선택 스레드가 시작돼도 Windows 런타임이 유지되도록 앱의 UI 스레드에서 초기화 수명을 관리한다. 촬영마다 작업 스레드에서 세션과 프레임 풀을 닫는다. [기술 결정](../specs/008-capture-modes/research.md)과 [검증 기록](../specs/008-capture-modes/results.md)을 구분한다.

### 구현 근거

- [Tauri 명령과 응답](https://v2.tauri.app/develop/calling-rust/) · [창별 권한과 앱 명령](https://v2.tauri.app/security/capabilities/) · [상태 관리](https://v2.tauri.app/develop/state-management/)
- [drag 파일 목록](https://docs.rs/drag/latest/drag/enum.DragItem.html) · [드래그 결과](https://docs.rs/drag/latest/drag/enum.DragResult.html) · [GTK 의존성 변경](https://github.com/crabnebula-dev/drag-rs/releases) · [TempDir 수명](https://docs.rs/tempfile/latest/tempfile/struct.TempDir.html)
- [xcap](https://docs.rs/crate/xcap/latest) · [Screenshot 포털](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html) · [GlobalShortcuts 포털](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
- [GitHub Spec Kit 공식 흐름](https://github.github.com/spec-kit/quickstart.html) · [CLI v1.5.1](https://github.com/github/spec-kit/releases/tag/v1.5.1)

</details>
