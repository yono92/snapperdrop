# SnapperDrop · Codex 작업 지침

## 시작할 때
이 폴더가 프로젝트 루트다. 새 하위 프로젝트를 만들거나 `specify init`으로 초기화하지 않는다. 문서와 숨김 폴더를 유지한다.

1. `.specify/memory/constitution.md`의 공통 원칙과 `docs/PRD.md`의 제품 동작을 읽는다.
2. `docs/ARCHITECTURE.md`에서 현재 기능의 경계와 예외를 확인한다.
3. `.specify/feature.json` 또는 `SPECIFY_FEATURE_DIRECTORY`가 가리키는 활성 기능의 `spec.md`, `plan.md`, `data-model.md`, `contracts/`, `tasks.md`를 읽는다. 이 배포본의 첫 기능은 `specs/001-native-file-drag`다.
4. 구현 요청은 지정된 작업 범위에서 처리한다. 사용자가 시작만 요청하면 첫 단위인 T001~T008을 우선한다. 문서 검토만 요청한 경우 구현을 시작하지 않는다.

## 작업 규칙
- 설명과 프로젝트 문서는 한국어로 작성한다. 코드 식별자와 IPC 필드는 설계서의 표기를 따른다.
- 기존 앱 코드가 있다. 기존 폴더 전체를 덮어쓰는 스캐폴딩을 피하고 필요한 파일을 루트에 병합한다. `src/`와 `src-tauri/`를 바로 아래에 둔다.
- Windows에서 `python3` 명령을 찾지 못하면 설치된 Python 3.11 이상을 `py -3` 또는 `python`으로 확인해 같은 스크립트를 실행한다. 경로에 공백이나 한글이 있어도 동작해야 한다.
- 활성 명세에 없는 캡처 기능이나 편집 기능을 001에 섞지 않는다. 경로를 받는 IPC, 클립보드 감시, 네트워크 전송을 추가하지 않는다.
- 자동 검사와 실기기 수신 결과를 구분한다. 실제 끝낸 작업만 `tasks.md`에서 표시한다. 실기기 미확인 항목은 `results.md`에 미시험으로 남긴다.
- 작업 종료 시 변경 파일, 실행한 시험, 남은 작업 ID를 보고한다. 다음 기능은 별도 Spec Kit 명세로 시작한다.
