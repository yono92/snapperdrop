# 진행 기록

- [x] R1 · [검증 워크플로](../../.github/workflows/desktop.yml) 및 [Rust 패키징](../../tools/release/pack.rs)을 구현하고 Linux 테스트 ZIP을 검사한다.
- [x] R1 · [Windows ZIP](../../tools/release/windows.rs), [MSIX](../../tools/release/windows/msix.rs) 및 [기존 키 서명](../../tools/release/sign.rs)을 Rust 도구로 통합한다.
- [x] R2 · [서명·캐시 시험](../../src/updates/mod.rs)에서 기존 Windows 피드 호환성과 다른 대상 거부를 확인한다.
- [x] R3 · [설치 시험](../../src/updates/unix/tests.rs)에서 파일 보호, 시작 확인과 복구를 검증한다.
- [x] R4 · [통합 도구](../../tools/release/assemble.rs)에서 입력 누락, 변경된 패키지와 중복 출력을 거부한다.
- [ ] R1–R4 · 실제 Mac에서 링크와 공증을 확인하고 각 배포 환경에서 이전 공개 버전과 새 버전 사이의 업데이트를 검증한다.
