import { spawnSync } from 'node:child_process';
import { constants, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync, unlinkSync } from 'node:fs';
import { randomUUID } from 'node:crypto';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { acceptanceTemplate } from './acceptance.mjs';
import { appRecord } from './record-app.mjs';
import { channelSettings, updaterConfig } from './update-channel.mjs';
import { createFeed, checkCandidate, updateReport, digest as sha } from './update-artifacts.mjs';
import {
  applicationVersion, checkSamples, freshInstaller, installerName, json, options, sha256,
  signingSettings, verifySignature,
} from './release-tools.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const target = 'x86_64-pc-windows-msvc';
const manifest = ['--manifest-path', 'src-tauri/Cargo.toml'];
const env = {
  ...process.env,
  CARGO_TARGET_DIR: join(root, 'src-tauri', 'target'),
  SNAPPER_BROWSER: process.env.SNAPPER_BROWSER || 'msedge',
};

const signing = {};
for (const key of Object.keys(env)) {
  if (/^TAURI_(?:SIGNING_)?PRIVATE_KEY(?:_PASSWORD|_PATH)?$/i.test(key)) {
    if (/^TAURI_SIGNING_PRIVATE_KEY(?:_PASSWORD)?$/i.test(key)) signing[key.toUpperCase()] = env[key];
    delete env[key];
    delete process.env[key];
  }
}

function run(program, args, childEnv = env) {
  const result = spawnSync(program, args, { cwd: root, env: childEnv, windowsHide: true, stdio: 'inherit' });
  if (result.error || result.status !== 0) {
    throw Error('실행 실패 · ' + (args[0] ?? program) + ' · ' + (result.error?.code ?? result.status));
  }
}
const node = (...args) => run(process.execPath, args);
const npm = (...args) => {
  const cli = process.env.npm_execpath ?? join(dirname(process.execPath), 'node_modules', 'npm', 'bin', 'npm-cli.js');
  if (!existsSync(cli)) throw Error('npm run package:windows로 실행하세요.');
  node(cli, ...args);
};
const cargo = (command, ...args) => run('cargo.exe', [command, ...manifest, ...args]);
const npmLock = resolve(root, 'package-lock.json');
const cargoLock = resolve(root, 'src-tauri/Cargo.lock');

async function build() {
  if (process.platform !== 'win32') throw Error('Windows 11 x64에서 실행하세요.');
  const settings = options(process.argv.slice(2));
  const channel = settings.channel ? channelSettings(settings.channel) : null;
  const version = applicationVersion(json(join(root, 'package.json')).version);
  const config = process.env.SNAPPER_SIGN_CONFIG ? resolve(root, process.env.SNAPPER_SIGN_CONFIG) : null;
  const overlay = config ? json(config) : null;
  const thumbprint = overlay ? signingSettings(overlay) : null;
  if (settings.requireSignature && !thumbprint) throw Error('SNAPPER_SIGN_CONFIG에 Windows 서명 설정을 지정하세요.');
  let notes;
  if (channel) {
    if (thumbprint !== channel.publisher || !signing.TAURI_SIGNING_PRIVATE_KEY || !process.env.SNAPPER_RELEASE_NOTES) {
      throw Error('채널의 게시자, 업데이트 서명 키와 공개용 변경 요약을 확인하세요.');
    }
    notes = readFileSync(resolve(root,process.env.SNAPPER_RELEASE_NOTES),'utf8').replace(/^\uFEFF/,'')
      .replaceAll('\r\n','\n').trim();
  }
  node('scripts/doctor.mjs');
  node('scripts/verify-project.mjs');

  if (settings.prepare) {
    if (!existsSync(npmLock)) npm('install','--package-lock-only','--ignore-scripts','--no-audit','--no-fund');
    if (!existsSync(cargoLock)) cargo('generate-lockfile');
  }
  if (!existsSync(npmLock) || !existsSync(cargoLock)) {
    throw Error('잠금 파일이 없습니다. 최초 빌드에만 --prepare-locks를 지정하세요.');
  }
  const npmHash = await sha256(npmLock);
  const cargoHash = await sha256(cargoLock);
  const verifyLocks = async () => {
    if (npmHash !== await sha256(npmLock) || cargoHash !== await sha256(cargoLock)) {
      throw Error('빌드 중에 잠금 파일이 바뀌었습니다. 원인을 확인하세요.');
    }
  };
  node('scripts/verify-project.mjs', '--locked');
  npm('ci', '--include=dev', '--no-audit', '--no-fund');
  npm('test');
  npm('run', 'build');
  npm('run', 'test:dom');
  npm('run', 'test:ui');
  node('scripts/verify-project.mjs', '--locked', '--dist');
  cargo('test', '--locked', '--target', target);
  cargo('clippy', '--locked', '--target', target, '--all-targets');
  await verifyLocks();
  if (settings.checksOnly) {
    console.log('자동 검사 완료. 설치 후보 생성은 생략했습니다.');
    return;
  }

  const started = Date.now();
  const id = randomUUID();
  const executable = appRecord(root,id);
  const folder = dirname(executable);
  mkdirSync(folder,{recursive:true});
  const merge = join(folder,id+'.json');
  const hook = join(root,'src-tauri','windows','record-app.nsh');
  const windows = {...overlay?.bundle.windows, nsis:{installerHooks:hook}};
  writeFileSync(merge,JSON.stringify({
    bundle:{windows,createUpdaterArtifacts:!!channel},
    ...(channel && {plugins:{updater:updaterConfig(channel)}}),
  }),{flag:'wx'});
  const args = ['--target',target,'--config',merge,'--ci'];
  if (channel) args.push('--features','update-'+settings.channel);
  try {
    npm('run','tauri','--','build','--no-bundle',...args,'--','--locked');
    await verifyLocks();
    // 최종 번들 단계에만 서명 키와 NSIS 컴파일 시점의 실행 파일 기록 방법을 전달한다.
    const cli = join(root,'node_modules','@tauri-apps','cli','tauri.js');
    run(process.execPath,[cli,'bundle','--bundles','nsis',...args],{
      ...env,...(channel ? signing : {}),SNAPPER_BUILD_NODE:process.execPath,
      SNAPPER_RECORD_APP:join(root,'scripts','record-app.mjs'),SNAPPER_RECORD_ID:id,
      SNAPPER_RECORD_UPDATES:channel ? '1':'0',
    });
    node('scripts/verify-project.mjs', '--locked', '--dist');
    await verifyLocks();
    await collect({version,channel,notes,settings,thumbprint,npmHash,cargoHash,started,executable});
  } finally {
    unlinkSync(merge);
    if (existsSync(executable)) unlinkSync(executable);
  }
}

async function collect({version,channel,notes,settings,thumbprint,npmHash,cargoHash,started,executable}) {

  const release = join(env.CARGO_TARGET_DIR, target, 'release');
  const filename = installerName(version);
  const installer = join(release, 'bundle', 'nsis', filename);
  freshInstaller(executable,started);
  const size = freshInstaller(installer, started);
  const samples = Array.from({ length: 5 }, (_, i) =>
    readFileSync(join(root, 'tests','fixtures','SnapperDrop-test-0' + (i+1) + '.png')));
  await checkSamples(executable, samples);
  const signature = verifySignature(installer, thumbprint);
  const appSignature = verifySignature(executable, thumbprint);
  const signed = signature === 'Valid' && appSignature === 'Valid';
  if (!signed && (settings.requireSignature || thumbprint)) {
    throw Error('앱과 설치 파일 모두 유효한 서명과 게시자 확인이 필요합니다.');
  }

  const builtUtc = new Date().toISOString();
  const out = join(root, 'artifacts', 'windows-' + version + '-' + builtUtc.replace(/[^\d]/g, ''));
  mkdirSync(join(root, 'artifacts'), { recursive:true });
  mkdirSync(out);
  const copy = join(out, filename);
  copyFileSync(executable,join(out,'snapperdrop.exe'),constants.COPYFILE_EXCL);
  copyFileSync(installer, copy, constants.COPYFILE_EXCL);
  const digest = await sha256(copy);
  if (digest !== await sha256(installer)) throw Error('설치 파일 복사본이 일치하지 않습니다.');
  const candidate = {
    product: 'SnapperDrop', version, target, filename, bytes: size, sha256: digest,
    appSha256: await sha256(executable), packageLockSha256: npmHash, cargoLockSha256: cargoHash,
    signature, appSignature, builtUtc, manualAcceptance: 'acceptance.json', published: false,
  };
  if (channel) {
    freshInstaller(installer+'.sig',started);
    const updateSignature = readFileSync(installer+'.sig','utf8');
    const feed = createFeed(channel,version,notes,builtUtc,updateSignature);
    candidate.update = { channel:settings.channel, publisher:thumbprint,
      manifestSha256:sha(feed), signatureSha256:sha(updateSignature) };
    checkCandidate(candidate,channel,readFileSync(copy),updateSignature,feed);
    writeFileSync(copy+'.sig',updateSignature,{flag:'wx'});
    writeFileSync(join(out,'latest.json'),feed,{flag:'wx'});
    writeFileSync(join(out,'update-acceptance.json'),JSON.stringify(updateReport(candidate),null,2)+'\n',{flag:'wx'});
  }
  writeFileSync(join(out, 'SHA256SUMS.txt'), digest + '  ' + filename + '\n', { flag: 'wx' });
  writeFileSync(join(out, 'candidate.json'), JSON.stringify(candidate, null, 2) + '\n', { flag: 'wx' });
  writeFileSync(join(out, 'acceptance.json'),
    JSON.stringify(acceptanceTemplate(candidate), null, 2) + '\n', { flag: 'wx' });
  node('scripts/verify-candidate.mjs', out, '--internal');
  if (channel) node('scripts/update-release.mjs','prepare',out);
  console.log('설치 후보 생성 완료 ·', out);
  if (!signed) console.warn('서명 미확인 상태입니다. 내부 시험용으로만 취급하세요.');
  console.log('설치·전달·복구·제거를 실측하고 docs/RELEASE.md의 공개 전 조건을 확인하세요.');
}

build().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
