import { readFileSync, lstatSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { acceptanceIssues, utcMillis } from './acceptance.mjs';
import { installerName, json, sha256, signingSettings, verifySignature } from './release-tools.mjs';
import { channelSettings } from './update-channel.mjs';
import { checkCandidate } from './update-artifacts.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));

async function verify() {
  const [folder, mode, ...extra] = process.argv.slice(2);
  if (!folder || folder.startsWith('-') || (mode && mode !== '--internal') || extra.length) {
    throw Error('npm run verify:windows -- <후보 폴더> [--internal] 로 실행하세요.');
  }
  const dir = resolve(root, folder);
  const version = json(join(root, 'package.json')).version;
  const meta = json(join(dir, 'candidate.json'));
  const filename = installerName(version);
  const installer = join(dir, filename);
  const app = join(dir,'snapperdrop.exe');
  if (!lstatSync(app).isFile() || await sha256(app) !== meta.appSha256) {
    throw Error('NSIS에 포함된 실행 파일 해시가 다릅니다.');
  }
  const info = lstatSync(installer);
  if (meta.product !== 'SnapperDrop' || meta.version !== version || meta.filename !== filename ||
      meta.target !== 'x86_64-pc-windows-msvc' || !info.isFile() || !info.size || meta.bytes !== info.size ||
      !/^[0-9a-f]{64}$/.test(meta.appSha256) || !(utcMillis(meta.builtUtc) <= Date.now())) {
    throw Error('버전, 대상 또는 파일 정보가 일치하지 않습니다.');
  }
  const digest = await sha256(installer);
  const sums = readFileSync(join(dir, 'SHA256SUMS.txt'), 'utf8').trimEnd();
  if (meta.sha256 !== digest || sums !== digest + '  ' + filename) throw Error('설치 파일 해시가 다릅니다.');
  if (meta.packageLockSha256 !== await sha256(join(root, 'package-lock.json')) ||
      meta.cargoLockSha256 !== await sha256(join(root, 'src-tauri', 'Cargo.lock'))) {
    throw Error('이 설치 후보를 빌드한 두 잠금 파일이 필요합니다.');
  }
  console.log('통과 · 설치 파일과 잠금 파일 해시, 버전 및 대상');
  if (meta.update) {
    const profile = channelSettings(meta.update.channel);
    checkCandidate(meta,profile,readFileSync(installer),readFileSync(installer+'.sig','utf8'),
      readFileSync(join(dir,'latest.json'),'utf8'));
    if (verifySignature(app,profile.publisher) !== 'Valid' ||
        verifySignature(installer,profile.publisher) !== 'Valid') {
      throw Error('보관한 앱과 설치 파일의 게시자 또는 바이트가 다릅니다.');
    }
    console.log('통과 · 005 앱·설치 파일 게시자와 버전이 포함된 업데이트 서명');
  }
  if (mode === '--internal') {
    console.log('내부 시험용 무결성만 확인했습니다. 서명과 실기기 검증은 별도입니다.');
    return;
  }
  const issues = acceptanceIssues(json(join(dir, 'acceptance.json')), meta);
  if (issues.length) throw Error('실기기 결과를 확인하세요 · ' + issues.join(', '));
  const config = process.env.SNAPPER_SIGN_CONFIG;
  if (!config || meta.signature !== 'Valid' || meta.appSignature !== 'Valid') {
    throw Error('서명된 설치 후보와 기존 게시자의 SNAPPER_SIGN_CONFIG가 필요합니다.');
  }
  const thumbprint = signingSettings(json(resolve(root, config)));
  if (meta.update && meta.update.publisher !== thumbprint) throw Error('다른 채널의 게시자입니다.');
  if (verifySignature(installer, thumbprint) !== 'Valid' || verifySignature(app,thumbprint) !== 'Valid') {
    throw Error('앱과 설치 파일의 게시자와 시각 인증을 확인할 수 없습니다.');
  }
  console.log('통과 · 게시자 서명과 실기기 기록의 필수 항목. 증거 내용과 공개 여부는 별도로 검토하세요.');
}
verify().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
