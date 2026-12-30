import { afterEach, expect, test } from 'vitest';
import { mkdtempSync, readFileSync, unlinkSync, rmdirSync, writeFileSync, utimesSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import {
  applicationVersion, checkNodeLock, checkSamples, freshInstaller, installerName, options, sha256, signatureStatus,
  signingSettings,
} from '../../scripts/release-tools.mjs';

const fingerprint = 'ab'.repeat(20);

test('호스트는 하나만 선택하며 웹뷰·갱신 의존성은 기본판에 한정한다', () => {
  const manifest = readFileSync('src-tauri/Cargo.toml', 'utf8');
  const build = readFileSync('src-tauri/build.rs', 'utf8');
  expect(manifest).toMatch(/^default = \["shell-tauri"\]/m);
  const iced = manifest.match(/^shell-iced = \[(.*)\]$/m)?.[1];
  for (const dep of ['iced', 'xcap', 'tray-icon', 'arboard']) {
    expect(iced).toContain('"dep:' + dep + '"');
  }
  expect(iced).not.toMatch(/tauri|wry|update/);
  expect(iced).toContain('"window-capture"');
  expect(manifest).toContain('"windows/Graphics_Capture"');
  expect(manifest).not.toContain('"xcap/wgc"');
  expect(manifest).toMatch(/^custom-protocol = \["shell-tauri", "tauri\/custom-protocol"\]/m);
  expect(build).toMatch(/cfg\(all\(feature = "shell-tauri", feature = "shell-iced"\)\)\]\s*compile_error!/);
  expect(build).toMatch(/cfg\(not\(any\(feature = "shell-tauri", feature = "shell-iced"\)\)\)\]\s*compile_error!/);
  expect(build).toMatch(/#\[cfg\(feature = "shell-iced"\)\]\s+assert!\(!test && !prod/);
});

test('시료 옵션과 다섯 PNG는 디버그 또는 단위 시험에만 포함한다', () => {
  const entry = readFileSync('src-tauri/src/lib.rs', 'utf8');
  const storage = readFileSync('src-tauri/src/storage/mod.rs', 'utf8');
  expect(entry).toMatch(/#\[cfg\(debug_assertions\)\]\s+fn fixture_count/);
  expect(storage).toMatch(/#\[cfg\(any\(debug_assertions, test\)\)\]\s+const FIXTURES/);
  expect(storage.match(/include_bytes!\("[^"]+SnapperDrop-test-0\d.png"\)/g)).toHaveLength(5);
});

test('일반·개발 의존성은 루트 선언과 해석된 버전을 모두 대조한다', () => {
  const pkg = { name: 'example', version: '1.0.0',
    dependencies: { '@scope/api': '2.1.0' }, devDependencies: { ui: '3.2.1' } };
  const base = { lockfileVersion: 3, packages: {
    '': pkg, 'node_modules/@scope/api': { version: '2.1.0' }, 'node_modules/ui': { version: '3.2.1' },
  } };
  expect(() => checkNodeLock(pkg, base)).not.toThrow();
  for (const change of [
    lock => { lock.lockfileVersion = 2; },
    lock => { lock.packages[''].name = 'another'; },
    lock => { lock.packages[''].version = '1.1.0'; },
    lock => { lock.packages[''].dependencies['@scope/api'] = '2.1.1'; },
    lock => { lock.packages['node_modules/@scope/api'].version = '2.2.0'; },
    lock => { lock.packages['node_modules/ui'].link = true; },
    lock => { delete lock.packages['node_modules/ui']; },
  ]) {
    const changed = structuredClone(base);
    change(changed);
    expect(() => checkNodeLock(pkg, changed)).toThrow();
  }
});

const settings = (overrides = {}) => ({
  bundle: {
    windows: {
      digestAlgorithm: 'sha256',
      certificateThumbprint: fingerprint.toUpperCase(),
      timestampUrl: 'https://timestamp.example.test/rfc3161',
      tsp: true,
      ...overrides,
    },
  },
});

let folder;
let file;
function temp(data) {
  folder = mkdtempSync(join(tmpdir(), 'SnapperDrop 검증 '));
  file = join(folder, '후보 [1].bin');
  writeFileSync(file, data, { flag: 'wx' });
  return file;
}
afterEach(() => {
  if (file) unlinkSync(file);
  if (folder) rmdirSync(folder);
  folder = file = undefined;
});

test('잠금 준비와 검사 전용 옵션을 구별하고 모르는 옵션은 거부한다', () => {
  expect(options([])).toEqual({ prepare: false, checksOnly: false, requireSignature: false });
  expect(options(['--checks-only', '--prepare-locks'])).toEqual({
    prepare: true, checksOnly: true, requireSignature: false,
  });
  expect(options(['--require-signature']).requireSignature).toBe(true);
  expect(() => options(['--no-test'])).toThrow();
  expect(() => options(['--require-signature','--checks-only'])).toThrow();
  expect(() => options(['--updates=test'])).toThrow();
  expect(() => options(['--require-signature','--updates=production','--updates=test'])).toThrow();
  expect(options(['--require-signature','--updates=test']).channel).toBe('test');
});

test('설치 파일에 세 부분의 수치 버전만 쓴다', () => {
  expect(installerName('0.1.0')).toBe('SnapperDrop_0.1.0_x64-setup.exe');
  for (const input of [null, 42, '../0.1.0', '0.1', '0.1.0-rc', '01.0.0', '0.0.65536']) {
    expect(() => applicationVersion(input)).toThrow();
  }
});

test('서명 오버레이로 다른 명령, 리소스, 배포 대상, 사용자 정보를 주입할 수 없다', () => {
  expect(signingSettings(settings())).toBe(fingerprint);
  for (const bad of [
    {}, null, { ...settings(), build: {} }, { bundle: { ...settings().bundle, resources: [] } },
    settings({ certificateThumbprint: 'bad' }), settings({ digestAlgorithm: 'sha1' }),
    settings({ signCommand: 'echo' }), settings({ allowDowngrades: true }), settings({ tsp: false }),
    ...['', 'http://example.test', 'https://user:pass@example.test', 'https://example.test/ bad',
      'file:///private', 'https://example.test/#hash'].map(timestampUrl => settings({ timestampUrl })),
  ]) {
    expect(() => signingSettings(bad)).toThrow();
  }
});

test('실제 게시자와 시각 인증을 모두 확인하고 확인 불능은 통과시키지 않는다', () => {
  const signed = { status: 'Valid', signer: fingerprint.toUpperCase(), timestamped: true };
  expect(signatureStatus(signed, fingerprint)).toBe('Valid');
  expect(signatureStatus({ ...signed, timestamped: false }, fingerprint)).toBe('NoTimestamp');
  expect(signatureStatus({ ...signed, signer: '88'.repeat(20), issuer: fingerprint }, fingerprint))
    .toBe('UnconfirmedPublisher');
  expect(signatureStatus(signed, null)).toBe('UnconfirmedPublisher');
  expect(signatureStatus({ ...signed, status: 'NotTrusted' }, fingerprint)).toBe('Unverified');
  expect(signatureStatus(null, fingerprint)).toBe('Unverified');
});

test('비어 있거나 이전에 만든 설치 파일을 재사용하지 않는다', () => {
  const candidate = temp('');
  const now = Date.now();
  expect(() => freshInstaller(candidate, now)).toThrow();
  writeFileSync(candidate, 'done');
  expect(freshInstaller(candidate, now)).toBe(4);
  const earlier = new Date(now - 60000);
  utimesSync(candidate, earlier, earlier);
  expect(() => freshInstaller(candidate, now)).toThrow();
});

test('한글과 공백을 포함한 경로에서 SHA-256을 계산한다', async () => {
  const hash = await sha256(temp('abc'));
  expect(hash).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
});

test('실행 파일을 나누어 읽는 경계에 개발 시료가 걸쳐 있어도 검출한다', async () => {
  const sample = readFileSync(new URL('../fixtures/SnapperDrop-test-01.png', import.meta.url));
  const candidate = temp(Buffer.alloc(65536));
  await expect(checkSamples(candidate, [sample])).resolves.toBeUndefined();
  writeFileSync(candidate, Buffer.concat([Buffer.alloc(65536 - 192), sample]));
  await expect(checkSamples(candidate, [sample])).rejects.toThrow(/개발용 PNG/);
  await expect(checkSamples(candidate, [])).rejects.toThrow(/시료/);
});
