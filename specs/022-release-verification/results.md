# 022 · Preview 9 distribution checks

2027-01-02 KST · [021 baseline](../021-release-readiness/results.md) · [Packaging](../../docs/FFMPEG.md) · [Reproduction](../../docs/DEVELOPMENT.md#release-readiness-checks)

**Draft only.** Windows ZIP and Store packages use external FFmpeg. The independent software encoder and matched source kit are for local evaluation. The previously published update feeds are unchanged.

## 확인한 범위

| 대상 | 결과 |
| --- | --- |
| Windows x64 | 전체 기능 Rust 시험에서 앱 142건, 배포 도구 12건, MCP 통합 1건 통과. 기본 제외 29건. |
| Windows 실제 모니터 | 2560×1440 100%와 3840×2160 150%에서 앱이 읽은 물리 좌표를 영역 선택기에 전달했다. 양방향 영역, 모니터 전체, 다른 모니터에서 해제 거부 및 재조회가 성공했다. 화면 픽셀이나 사용자 창 내용은 수집하지 않았다. |
| 실제 오디오 | 외부 FFmpeg로 입력 장치와 시스템 출력을 각각 최대 4.75초 시험했다. 마이크는 PCM 신호와 AAC 인코딩을 확인했다. 시스템 출력은 PCM 0바이트였다. AAC 파일 생성만으로 시스템 소리를 통과 처리하지 않았다. 시험 종료 후 원본 잔여 파일 0개. |
| Linux x64 | 앱 128건, 배포 도구 4건, MCP 통합 1건 통과. 기본 제외 30건. 새 ZIP과 DEB·AppImage 추출본의 실행 파일이 일치했다. 임시 dpkg 루트에서 설치·재설치·제거와 별도 파일 보존을 확인했다. |
| Linux 접근성 | [AccessKit 어댑터](../../src/iced_ui/accessibility.rs)가 키보드 메뉴를 AT-SPI로 제공한다. 첫 화면에서 GTK 대조 창은 노드 6개와 이름 있는 버튼 1개, 앱은 노드 7개와 이름 있는 버튼 3개를 노출했다. 언어 선택은 별도의 선택 컨트롤이다. |
| Linux 배율 | [회귀 검사](../../scripts/test-accessibility-linux.sh)에서 AT-SPI 리더가 활성화된 전용 세션을 사용했다. 세 패키지 각각 100·125·150·200%에서 창 크기, Tab 초점, 언어 선택과 한·영 버튼 이름을 검증했다. 총 12개 조합 통과. |
| Linux Wayland | 격리된 GNOME Shell 42.9 및 KWin 5.24.7에서 ZIP·DEB·AppImage 추출본의 창 제목과 렌더링 버퍼를 확인했다. 각 포털에서 CreateSession, SelectSources, Close가 성공했다. Plasma 셸 초기화 경고가 있었다. |
| Windows 패키지 | 일반 ZIP·Store용 MSIX의 EXE와 고지문이 같았다. 일반 ZIP, Store MSIX, 시험용 Media ZIP·MSIX를 풀고 각각 MCP 6개 도구와 임의 경로 거부를 확인했다. 동봉판은 일반 업데이트 검사와 Store 식별자 입력 시 거부됐다. |
| FFmpeg | 원본 5개를 대조하고 소스 ZIP을 빈 디렉터리에 풀어 오프라인으로 빌드했다. 같은 도구 버전에서 실행 파일, 입력 ZIP, 소스 ZIP이 바이트 단위로 일치했다. 동봉 ZIP과 MSIX마다 미디어 검사 6건 통과. 합성 AAC 입력 두 신호를 양쪽 채널에서 디코딩하고 무음 검토본에서 음성 트랙이 제거된 것을 확인했다. |

## 소스 재빌드에서 발견한 문제

첫 소스 ZIP에는 libvpx의 임시 경로를 고정하는 명령이 누락돼 재빌드한 실행 파일의 해시가 달랐다. [빌드 명령](../../scripts/ffmpeg/build.sh)과 [묶음 생성 검사](../../scripts/ffmpeg/assemble.py)를 보완하고 두 ZIP과 Media 시험본을 다시 생성했다. [최종 해시](../../docs/FFMPEG.md#matched-build-for-trial-022)에 대응하는 파일만 검증에 사용한다. 일반 Windows ZIP과 Store 패키지에는 이 인코더가 없다.

## 한계와 다음 검증

- 접근성은 기존 키보드 메뉴를 기준으로 한다. 보조 창과 편집 캔버스의 모든 요소, 실제 Orca 음성 및 다른 OS의 화면 읽기 도구는 검증 범위 밖이다. 민감한 MCP 공유는 앱의 별도 확인 단계를 유지한다.
- 실제 Windows 모니터의 캡처 이미지와 녹화 경계, 물리 GNOME·Plasma에서 사용자 승인·거절·철회 후 스트림 전달, 실제 시스템 소리와 장시간 동기화를 추가 검증해야 한다. [이전 30분 시험](../021-release-readiness/results.md)은 합성 영상이며 이번 인코더의 장시간 시험으로 계산하지 않는다.
- Windows 배포용 인증서, macOS Developer ID와 공증 자격 증명을 적용하지 않았다. 이전 MSIX 설치 시험은 격리된 LocalTest용이며 Store 제품의 설치 승인을 의미하지 않는다.
- 일반 Windows 배포 검토본에 인코더를 동봉하지 않았다. [별도 소스 키트와 공개 조건](../../docs/FFMPEG.md)을 검토하고 배포 채널과 코덱별 권리를 확인해야 한다.
