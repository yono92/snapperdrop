import { readFileSync } from 'node:fs';
import { test,expect } from 'vitest';
import { preflight } from '../../scripts/check-dispatch.mjs';

test('비공개 소스의 정확한 버전과 검토한 잠금 파일 두 개를 요구하고 키는 받지 않는다', () => {
  const env = {REQUESTED_VERSION:'0.1.0',PRIVATE_SOURCE:'true'};
  const run = (extra,missing) => () => preflight({...env,...extra},'0.1.0',f => f !== missing);
  expect(run({})).not.toThrow();
  for (const field of [{PRIVATE_SOURCE:'false'},{REQUESTED_VERSION:'0.1.1'},
    {REQUESTED_VERSION:'0.1.0; dir'}, {SNAPPER_SIGN_CONFIG:'설정'}, {tauri_signing_private_key:'키'},
    {TAURI_PRIVATE_KEY:'이전 설정'}, {TAURI_SIGNING_PRIVATE_KEY_PATH:'경로'}]) {
    expect(run(field)).toThrow();
  }
  for (const name of ['package-lock.json','src-tauri/Cargo.lock']) expect(run({},name)).toThrow();
});

test('수동 작업은 커밋을 고정하고 비공개 내부 후보만 보관한다', () => {
  const script = readFileSync('.github/workflows/update-candidate.yml','utf8').replaceAll('\r\n','\n');
  expect(script).toContain("'on':\n  workflow_dispatch:");
  expect(script).toContain('permissions:\n  contents: read\n\njobs:');
  expect(script).toContain('if: github.event.repository.private == true');
  expect(script).toContain('persist-credentials: false');
  expect(script).toContain('node scripts/check-dispatch.mjs');
  expect(script).toContain('node scripts/verify-project.mjs --locked');
  expect(script).toContain('run: npm.cmd run package:windows\n');
  expect(script).not.toMatch(/\b(?:secrets|write|push|schedule|pull_request|repository_dispatch|always)\b|gh release|--updates|--prepare-locks/i);
  const actions = [...script.matchAll(/\buses:\s*(.+)/g)].map(m => m[1]);
  expect(actions).toHaveLength(3);
  for (const action of actions) expect(action).toMatch(/^actions\/(checkout|setup-node|upload-artifact)@[a-f0-9]{40} # v6$/);
});
