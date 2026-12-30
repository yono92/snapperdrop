// 설치 후보 하나에 연결하는 실기기 시험 기록이다. 자동 검사 결과를 실측값으로 채우지 않는다.
const checks = [
  ['001-SC01-desktop', 10, '바탕화면에서 PNG 1장 원본 일치'],
  ['001-SC01-folder', 10, '탐색기에서 PNG 1장 원본 일치, 한글과 공백 포함'],
  ['001-SC01-web', 10, '브라우저 첨부 후 원본 일치, 중복·자동 제출 없음'],
  ['001-SC02', 3, 'Esc, 거부, 시작 실패 각각 같은 사진 재시도'],
  ['001-SC03', 4, '0, 30, 590, 610초에 별도 파일 첫 읽기와 정리 확인'],
  ['001-SC04', 3, '3장 중 두 번째, 3장 모두, 5장 모두의 내용과 순번'],
  ['002-SC001-100', 10, '100%에서 정방향·역방향·모서리, 경계 오차와 자체 창 혼입 없음'],
  ['002-SC001-125', 10, '125%에서 정방향·역방향·모서리, 경계 오차와 자체 창 혼입 없음'],
  ['002-SC001-150', 10, '150%에서 정방향·역방향·모서리, 경계 오차와 자체 창 혼입 없음'],
  ['002-SC002', 5, '한 장부터 다섯 장까지 추가·취소·실패 복원 및 한도 확인'],
  ['002-SC003', 1, '권한·미지원 처리와 취소 후 재시도, 임의 범위 촬영 없음'],
  ['003-SC001-fold', 1, '6초 자동 접기, 포인터·키보드·드래그 조작 중 유지'],
  ['003-SC001-open', 5, '최근 호출 및 이전 작업 선택, 혼합 배율에서 카드 위치 확인'],
  ['003-SC002', 1, '중간 사진 제거와 순번, 명시적 복사 전후 클립보드 확인'],
  ['003-SC003', 1, '다섯 작업, 10분 만료, 종료 후 빈 목록, 삭제 후 899초 첫 읽기'],
  ['004-SC001', 10, '한 프로세스에서 재호출과 묶음 유지, 잘못된 인자로 촬영하지 않음'],
  ['004-SC002', 5, '각 경로별 촬영과 최근 열기, 키 충돌과 메뉴 부재 시 대체 경로'],
  ['004-SC003', 1, '새 사용자 설치, 오프라인 실행, 종료·제거 후 사용자 파일 보존'],
  ['007-SC001', 5, '정방향·역방향·겹침·가장자리 가림과 화살표, 가림 안 원본 노출과 표시 밖 변경 0픽셀'],
  ['007-SC002', 5, '입력 중단·실행 취소·다시 실행·대상 전환·뒤로 가기, 작은 창에서 키보드 입력과 전달 없음'],
  ['007-SC003', 6, '크기가 다른 2·3·5장을 가로와 세로로 합치고 순서·치수·흰 여백 일치'],
  ['007-SC004', 1, '복사·드롭한 결과 한 장과 복귀한 원본 묶음 확인, 다른 작업 노출 없음'],
  ['007-SC005', 2, '원본과 결과 각 899초 첫 읽기, 복귀·삭제·종료 시 보존과 원래 만료·작업 수 유지'],
  ['007-SC006', 5, '과대 크기·저장 실패·만료·중복 승인·순서 위조 거부와 복구 후 재시도'],
];

export function acceptanceTemplate(candidate) {
  return {
    version: candidate.version,
    target: candidate.target,
    installerSha256: candidate.sha256,
    testedUtc: '',
    environment: { windowsBuild: '', explorer: '', browser: '', webview2: '', monitors: '' },
    checks: checks.map(([id, minimum, title]) => ({
      id, minimum, title, passed: null, failed: null, evidence: '',
    })),
  };
}

const filled = value => typeof value === 'string' && value.trim().length > 0;

export function utcMillis(value) {
  if (!filled(value) || !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,3})?Z$/.test(value)) return NaN;
  const time = Date.parse(value);
  // Date.parse는 2월 30일 등을 다음 달로 보정할 수 있다.
  return Number.isFinite(time) && new Date(time).toISOString().slice(0, 19) === value.slice(0, 19)
    ? time : NaN;
}

export function acceptanceIssues(report, candidate) {
  const issues = [];
  const template = acceptanceTemplate(candidate);
  for (const field of ['version', 'target', 'installerSha256']) {
    if (report?.[field] !== template[field]) issues.push(field);
  }
  const tested = utcMillis(report?.testedUtc);
  const built = utcMillis(candidate.builtUtc);
  if (!(built <= tested && tested <= Date.now())) issues.push('testedUtc');
  for (const field of Object.keys(template.environment)) {
    if (!filled(report?.environment?.[field])) issues.push(field);
  }
  const entries = Array.isArray(report?.checks) ? report.checks : [];
  if (entries.length !== checks.length) issues.push('checks');
  for (const [id, minimum, title] of checks) {
    const matches = entries.filter(entry => entry?.id === id);
    const entry = matches[0];
    if (matches.length !== 1 || entry.minimum !== minimum || entry.title !== title ||
        !Number.isSafeInteger(entry.passed) || entry.passed < minimum ||
        entry.failed !== 0 || !filled(entry.evidence)) issues.push(id);
  }
  return issues;
}
