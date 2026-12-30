# 008 · 확인 절차

Windows 11 x64 개발 환경에서 [006 도구 준비](../006-iced-migration/quickstart.md)를 따른다. 이전 시험판에서 필요한 사진을 보관한 뒤 트레이로 종료한다. 다른 실행 파일을 동시에 열면 기존 프로세스에 요청이 전달된다.

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features shell-iced
cargo run --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features shell-iced -- --recent
```

[입력 계약](contracts/selection.md), [성공 기준](spec.md#성공-기준)과 [결과표](results.md)를 함께 사용한다. 개인정보가 없는 합성 무늬만 쓴다.

1. [시험 패턴](../../tests/region/index.html)을 표시한다. 카드, 단축키, 트레이, `--capture`, ‘한 장 더’마다 첫 동작으로 드래그한다. Tab으로 도구를 숨기고 원래 위치도 역방향으로 선택한다.
2. 서로 다른 무늬의 창 두 개를 겹친다. 창 모드에서 각 창의 노출된 부분을 가리키고 테두리와 일치하는지 확인한 뒤 클릭한다. 결과에 가린 앞 창이나 선택 도구가 없는지 확인한다. 최대화에서도 반복한다.
3. 기본 모니터 왼쪽에 배율이 다른 모니터를 둔다. ‘전체 화면’을 선택한 뒤 화면을 클릭하기 전까지 캡처되지 않는지 확인한다. 각 화면을 한 번씩 캡처해 크기와 모서리 무늬를 확인한다. 기본 모니터를 바꿔 반복한다.
4. 세 모드를 섞어 5장을 만들고 [외부 파일 수신](../006-iced-migration/quickstart.md#3-최소-시험과-중단-지점), [편집과 합치기](../007-photo-tools/quickstart.md)를 확인한다.
5. 추가 촬영에서 ×, Esc, 오른쪽 클릭, 창 소멸·이동, 화면 변경, 촬영 제한을 시험한다. 원본과 장수 유지, 다시 촬영 가능한 상태, 뒤쪽 창·전체 화면 대체 촬영 0건을 확인한다.

### Windows 창 캡처 자동 시험

대화형 Windows 11 세션에서 아래 명령을 실행하면 포커스를 요청하지 않는 흑백 합성 창 두 개가 잠깐 나타난다. 이 시험이 만든 창을 번갈아 네 번 촬영해 각각 크기와 세 지점의 픽셀을 대조한다. 외부 앱을 고르는 사용자 입력은 시험하지 않는다.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked --no-default-features --features shell-iced occluded_synthetic_window -- --ignored --test-threads=1
```
