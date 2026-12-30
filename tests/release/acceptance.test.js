import { expect, test } from 'vitest';
import { acceptanceIssues, acceptanceTemplate } from '../../scripts/acceptance.mjs';

const candidate = {
  version: '0.1.0', target: 'x86_64-pc-windows-msvc',
  sha256: 'ac'.repeat(32), builtUtc: '2024-01-01T08:00:00Z',
};

function example() {
  const report = acceptanceTemplate(candidate);
  report.testedUtc = '2024-01-01T10:00:00Z';
  for (const key of Object.keys(report.environment)) report.environment[key] = '테스트 값';
  for (const entry of report.checks) {
    entry.passed = entry.minimum;
    entry.failed = 0;
    entry.evidence = '자동 시험 전용 예시';
  }
  return report;
}

test('빈 양식에는 실측값을 넣지 않고 모든 필수 검사를 보류한다', () => {
  const template = acceptanceTemplate(candidate);
  expect(template.checks.every(c => c.passed === null && c.failed === null)).toBe(true);
  const issues = acceptanceIssues(template, candidate);
  expect(issues).toEqual(expect.arrayContaining(['testedUtc', 'browser', ...template.checks.map(c => c.id)]));
  expect(acceptanceIssues(null, candidate).length).toBeGreaterThan(0);
  expect(acceptanceIssues(example(), candidate)).toEqual([]);
});

test('다른 설치 파일·버전·대상 또는 빌드 전 시험 결과는 사용할 수 없다', () => {
  const report = example();
  report.installerSha256 = '00'.repeat(32);
  report.version = '0.0.9';
  report.target = 'other';
  report.testedUtc = '2023-12-31T00:00:00Z';
  expect(acceptanceIssues(report, candidate)).toEqual(['version','target','installerSha256','testedUtc']);
  for (const time of ['tomorrow', '2024-01-02', '2024-01-02Z', '2024-02-30T10:00:00Z',
    '2024-02-28T24:00:00Z', '2999-01-01T00:00:00Z']) {
    expect(acceptanceIssues({ ...example(), testedUtc: time }, candidate)).toContain('testedUtc');
  }
});

test('통과 수가 높아도 날짜가 잘못되거나 시험 내용과 기준이 바뀌면 승인하지 않는다', () => {
  const report = example();
  report.testedUtc = '2024-02-29T10:00:00.123Z';
  expect(acceptanceIssues(report, candidate)).toEqual([]);
  expect(acceptanceIssues(report, { ...candidate, builtUtc: 'invalid' })).toEqual(['testedUtc']);
  for (const entry of report.checks) entry.passed += 20;
  report.checks[0].title = '부분 검사';
  report.checks[1].minimum = 1;
  expect(acceptanceIssues(report, candidate)).toEqual(report.checks.slice(0, 2).map(row => row.id));
});

test('편집 전 양식이나 누락된 가림·합치기·899초 증거로는 공개할 수 없다', () => {
  const report = example();
  const edits = report.checks.filter(entry => entry.id.startsWith('007-'));
  expect(edits.map(entry => entry.minimum)).toEqual([5, 5, 6, 1, 2, 5]);
  const old = { ...report, checks: report.checks.filter(entry => !entry.id.startsWith('007-')) };
  expect(acceptanceIssues(old, candidate)).toEqual(['checks', ...edits.map(entry => entry.id)]);
  edits[0].failed = 1;
  edits[2].passed = 5;
  edits[4].evidence = '';
  expect(acceptanceIssues(report, candidate)).toEqual(['007-SC001', '007-SC003', '007-SC005']);
});

test('임의로 바꾼 기준, 실패, 증거 누락, 중복 항목은 통과하지 않는다', () => {
  const report = example();
  const entries = report.checks;
  entries[0].passed = entries[0].minimum = 9;
  entries[1].failed = 1;
  entries[2].evidence = '   ';
  entries[3].passed = 3.5;
  const previous = entries[4].id;
  entries[4] = entries[5];
  expect(acceptanceIssues(report, candidate)).toEqual([
    ...entries.slice(0,4).map(r => r.id), previous, entries[5].id,
  ]);
});
