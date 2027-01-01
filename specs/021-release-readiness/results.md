# 021 · Preview 9 release readiness

2027-01-02 KST · [앱 기준 28b52ca](https://github.com/yono92/snapperdrop/commit/28b52ca4463b48630daf1c72d8a9ea20c920f1a6) · [배포 도구 7cf7658](https://github.com/yono92/snapperdrop/commit/7cf7658aff436bb55287364a6eb107a647052ff2) · [이전 시험 기록](../020-production-readiness/results.md)

**Hold public distribution.** The test branch contains an offline Windows encoder experiment, an FFmpeg dependency for the DEB and additional release checks. The Media ZIP and Media LocalTest MSIX stay local. Public ZIPs, update metadata and the Store listing remain unchanged.

## 배포 판단

| 항목 | 검증 내용 | 남은 조건 |
| --- | --- | --- |
| FFmpeg | Windows 동봉 시험본 2종, DEB 필수 의존성, [라이선스와 제공 방식](../../docs/FFMPEG.md) | 동봉 공개 전 대응 소스·빌드 스크립트 및 배포 조건 검토. 일반 배포본은 외부 인코더 사용 |
| 녹화 | 1080p 30분 합성 녹화 완료. 두 번째 프레임에서 1회 중복. 합성 PCM 두 트랙, 무음 공유와 일시정지 검증 | 실제 장치 녹음은 추가로 하지 않았다. 마이크·시스템 소리의 신호, 동기화, 권한 회수와 장시간 실제 화면 시험 필요 |
| 서명 | Windows 업데이트용 키 일치 확인, 두 Mac의 기존 임시 서명 시험 기록 재사용 | Windows 배포용 Authenticode 인증서와 타임스탬프, macOS Developer ID 서명·공증·스테이플링 |
| 설치·복구 | 공개 Windows ZIP 업데이트·손상 복구, Linux 격리 설치 및 재설치·제거. 시험용 MSIX 설치·업데이트·재설치 성공. | 실제 Store 설치본의 동일 제품 ID 업그레이드, macOS 설치 및 복구 |
| Linux | 가상 GNOME Shell·KWin에서 세 형식 모두 창 표시, 별도 포털 준비 단계 검증 | 실제 GNOME·Plasma에서 사용자 승인·거부·철회, 화면 위치, 영상·음성, 드래그 |
| 접근성·DPI | 가상 모니터 배율 변경 확인. **Linux AT-SPI 실패** | Iced 화면의 이름·역할·상태와 초점 노출, Orca·Narrator·VoiceOver, 물리 모니터의 선택·녹화 경계 검증 |
| GitHub·Store | 한·영 릴리스 노트, Store 안내와 MSIX 로컬 초안 | 미해결 항목 검토 후 병합·릴리스 판단. Partner Center의 실제 버전 및 심사 상태 확인 후 별도 제출 |

## Windows 녹화와 오디오

- Preview 9 릴리스 모드에서 합성 프레임을 실시간으로 30분간 녹화했다. 무음 H.264, 1920×1080, 30 FPS, 1800.000초, 5,339,020바이트다. 0·900·1799초 미리보기가 열렸다. 녹화기는 타임 슬롯 누락을 표시했다. 전 프레임을 디코딩한 결과 54,000개 중 고유 카운터 53,999개, 중복 1개, 유효 29.999 FPS로 확인됐다. 두 번째 프레임이 첫 프레임을 한 번 반복했고 이후 카운터 역행이나 중간 번호 누락은 없었다. 정적인 합성 배경에 카운터를 넣었으므로 실제 게임·다중 모니터·장치 오디오 부하를 대표하지 않는다.
- 1080p에서 10초 진행, 5초 정지, 10초 재개 후 저장했다. 한글과 공백이 포함된 경로에서 20.000초, 600프레임, 고유 카운터 598개, 중복 2개, 중간 카운터 누락 1개, 유효 29.9 FPS를 확인했다. 독립 검증은 [프레임 카운터 판독기](../../scripts/verify-recording.mjs)를 사용했다.
- [Windows Media 검사](../../scripts/test-windows-media.ps1)는 일반 후보와 실행 파일을 대조한 뒤, 압축을 푼 임시 위치에 같은 소스의 라이브러리 시험 실행 파일을 두었다. 환경 변수와 PATH의 대체 인코더를 배제했다. ZIP과 LocalTest MSIX에서 각각 6건을 통과했다. 녹화·정지, 선택 음성 병합·무음 내보내기, 끝부분의 소리 보존, WebM 변환·구간 경계, 인코더 자동 선택을 검사했다.
- 서로 다른 두 합성 트랙에 48 kHz 기준 1000·18000번째 샘플 신호를 넣었다. 동봉한 실행 파일로 AAC를 다시 디코딩한 뒤 두 위치의 신호를 좌우 채널에서 확인하고 무음 검토본에 영상 트랙만 남는지 검사했다. 마이크나 시스템 출력 장치는 열지 않았다.

## Windows 패키지와 복구

- 일반 ZIP과 Store용 MSIX 모두 빌드 중 라이브러리 142건, 추가 시험 1건을 통과했다. 기본 실행에서 제외한 라이브러리 시험은 22건이다. 배포 도구 11건, 로컬 업데이트 검사 8건도 통과했다. Clippy 일반 검사는 완료됐다. 경고를 오류로 다루면 앱의 기존 경고 5개가 남아 실패한다.
- [기존 공개판 업데이트 검증](https://github.com/yono92/snapperdrop/actions/runs/53177784011)은 독립 Windows 머신 2대에서 Preview 6과 7의 서명된 업데이트를 사용했다. 정상 교체와 손상 후 복구 각각 첫 창 재시작, 준비 폴더 제거, 파일 4개 대조까지 통과했다. Preview 9 자동 업데이트 서명은 만들지 않았다.
- [호스팅된 MSIX 설치 시험](https://github.com/yono92/snapperdrop/actions/runs/53179433773)은 일회용 Windows VM에서 별도 LocalTest 식별자와 내보내기 불가능한 시험 키만 사용했다. 같은 실행 파일을 패키지 버전 1.0.0.0 및 1.0.1.0으로 만들어 임시 서명과 검증을 통과했다. 최초 설치, 잘린 패키지 거절과 1.0.0.0 유지, 1.0.1.0 업데이트와 LocalState 표식 보존, 제거·재설치, 인증서·키 삭제를 확인했다. 패키지 등록과 파일 해시에 대한 시험으로, Store의 실제 제품 업데이트와 앱 데이터 마이그레이션은 별도 검증 대상이다.
- 일반 ZIP은 도구의 표준 4개 파일 검사를 통과했다. Store 후보는 기존 로컬 제품 정보에 임시 버전 `1.0.5.0`을 적용했다. MakeAppx로 풀어 식별자와 x64 버전, ZIP과 동일한 EXE 및 고지문을 확인했다. 두 일반 패키지에는 FFmpeg가 없다. 동봉 ZIP을 표준 검사에 전달하거나 동봉 MSIX에 Store 정보를 지정하면 거절됐다.
- 네 패키지의 추출된 실행 파일 모두 MCP 도구 6개를 열거하고 임의 경로를 거부했다. MSIX를 풀어 실행하는 방식은 패키지 등록·가상화나 실제 Store 심사와 구분한다.
- 로컬 사용자 및 컴퓨터 인증서 저장소에서 사용 가능한 코드 서명 인증서가 없었다. 업데이트 무결성 키는 Windows 게시자 서명과 용도가 다르다. [Microsoft Store는 인증 통과 후 MSIX를 다시 서명한다](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements). 이 절차가 별도 배포하는 EXE를 서명해 주지는 않는다.

## Linux · macOS

- Ubuntu 22.04의 APT 설치 시뮬레이션에서 `--no-install-recommends`를 지정해도 ffmpeg와 snapperdrop 모두 선택됐다. 시스템에 설치하지 않았다. 별도 임시 dpkg 루트에서 의존성 확인을 생략하고 DEB를 두 번 설치한 뒤 제거했다. 예시 MP4가 남았고, DEB·AppImage·ZIP의 실행 파일 대조와 MCP 점검을 통과했다.
- WSL의 전용 Xvfb, 독립 D-Bus, 중첩 GNOME Shell 42.9와 KWin Wayland 5.24.7에서 검사했다. ZIP, DEB 추출본, AppImage 추출본의 AppRun 각각 창 제목과 Wayland 버퍼 제출을 확인했다. GNOME에서 일부 시스템 서비스 경고와 KDE Plasma 셸 초기화 경고가 발생했다. KWin과 각 포털은 동작했다.
- 실제 GNOME·KDE 백엔드에서 [포털 점검](../../scripts/check-screencast-session.py)의 CreateSession, SelectSources, Close가 성공했다. 앱 실행과 독립된 D-Bus 시험이다. 공유 시작 요청을 따로 취소하자 GNOME에서 종료된 세션, KDE에서 사라진 요청에 대한 오류가 나왔으며 다음 준비 요청은 통과했다. 취소·승인 전체 경로는 미통과로 유지한다.
- GNOME 가상 모니터 2대가 100%·200% 배율을 보고했다. 가상 화면을 연결·해제했을 때 창 버퍼가 360×532 → 720×1064 → 360×532로 바뀌었다. X11에서는 100·125·150·200%에서 각각 360×532, 450×665, 540×798, 720×1064를 확인했다.
- [접근성 회귀 시험](../../scripts/test-accessibility-linux.sh)에서 GTK 대조 창은 노드 6개와 이름이 있는 버튼 1개가 감지됐다. 앱 첫 화면은 네 배율 모두 노드 0개였다. 이 실패를 검출하면 스크립트가 0이 아닌 상태로 종료한다.
- 두 macOS 후보는 [Apple Silicon·Intel 빌드](https://github.com/yono92/snapperdrop/actions/runs/53136925205)의 기존 ZIP을 재사용하고 해시를 대조했다. 배포용 인증서와 공증 자격 증명을 사용하지 않았다.

## 재현과 파일

[시험 명령](../../docs/DEVELOPMENT.md#release-readiness-checks) · [Windows Media 동봉 제한](../../docs/FFMPEG.md) · [배포 절차](../../docs/RELEASE.md)

이 작업 환경의 `artifacts/021/`에는 패키지 9개, `SHA256SUMS.txt`, 채널별 초안과 합성 시험 자료가 있다. 이 디렉터리는 Git에서 제외한다. Store 식별 정보와 테스트 바이너리는 커밋하지 않는다.
