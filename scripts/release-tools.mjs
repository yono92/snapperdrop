import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { createReadStream, existsSync, readFileSync, readdirSync, lstatSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

// 루트 선언이 같아도 실제로 설치되는 직접 의존성의 해석 결과가 다를 수 있다.
export function checkNodeLock(pkg, lock) {
  assert.ok(Number.isInteger(lock?.lockfileVersion) && lock.lockfileVersion >= 3,
    'npm 잠금 파일 형식을 확인하세요.');
  const root = lock.packages?.[''];
  assert.equal(root?.name, pkg.name, 'npm 잠금 파일의 앱 이름이 다릅니다.');
  assert.equal(root?.version, pkg.version, 'npm 잠금 파일의 앱 버전이 다릅니다.');
  for (const section of ['dependencies', 'devDependencies']) {
    assert.deepEqual(root[section], pkg[section], section + ' 선언이 다릅니다.');
    for (const [name, expected] of Object.entries(pkg[section] ?? {})) {
      const installed = lock.packages['node_modules/' + name];
      assert.ok(installed && !installed.link && installed.version === expected,
        name + '의 잠금 버전이 고정한 버전과 다릅니다.');
    }
  }
}

export function options(args) {
  const flags = new Set(['--prepare-locks', '--checks-only', '--require-signature',
    '--updates=test', '--updates=production']);
  if (args.some(arg => !flags.has(arg))) throw Error('알 수 없는 빌드 옵션입니다.');
  const updates = args.filter(arg => arg.startsWith('--updates='));
  if (updates.length > 1 || updates.length && !args.includes('--require-signature')) {
    throw Error('업데이트 채널 하나와 --require-signature를 함께 지정하세요.');
  }
  if (args.includes('--checks-only') && args.includes('--require-signature')) {
    throw Error('검사 전용 실행에는 서명할 설치 파일이 없습니다.');
  }
  return {
    prepare: args.includes('--prepare-locks'),
    checksOnly: args.includes('--checks-only'),
    requireSignature: args.includes('--require-signature'),
    ...(updates.length ? {channel:updates[0].split('=')[1]} : {}),
  };
}

export function applicationVersion(version) {
  if (typeof version !== 'string' || !/^(?:0|[1-9]\d{0,4})(?:\.(?:0|[1-9]\d{0,4})){2}$/.test(version) ||
      version.split('.').some(part => Number(part) > 65535)) {
    throw Error('설치 후보의 버전 형식을 확인하세요.');
  }
  return version;
}

export function signingSettings(config) {
  const settings = config?.bundle?.windows;
  const fields = ['certificateThumbprint', 'digestAlgorithm', 'timestampUrl', 'tsp'];
  const url = typeof settings?.timestampUrl === 'string' && URL.canParse(settings.timestampUrl)
    ? new URL(settings.timestampUrl) : null;
  if (Object.keys(config ?? {}).length !== 1 || Object.keys(config?.bundle ?? {}).length !== 1 ||
      !settings || settings.tsp !== true || Object.keys(settings).some(key => !fields.includes(key)) ||
      typeof settings.certificateThumbprint !== 'string' ||
      !/^[a-fA-F0-9]{40}$/.test(settings.certificateThumbprint) ||
      settings.digestAlgorithm !== 'sha256' ||
      url?.protocol !== 'https:' || url.username || url.password || url.hash ||
      /[\s\\]/.test(settings.timestampUrl)) {
    throw Error('Windows 서명 설정을 확인하세요.');
  }
  return settings.certificateThumbprint.toLowerCase();
}

export async function sha256(file) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest('hex');
}

export function signatureStatus(info, thumbprint) {
  if (info?.status !== 'Valid' || !/^[a-f0-9]{40}$/i.test(info?.signer ?? '')) return 'Unverified';
  if (info.timestamped !== true) return 'NoTimestamp';
  if (!thumbprint || info.signer.toLowerCase() !== thumbprint.toLowerCase()) return 'UnconfirmedPublisher';
  return 'Valid';
}

export function verifySignature(file, thumbprint) {
  if (process.platform !== 'win32') return 'NoSignTool';
  const kits = process.env.WindowsSdkDir || join(process.env['ProgramFiles(x86)'] || process.env.ProgramFiles,
    'Windows Kits', '10');
  const bin = join(kits, 'bin');
  if (!existsSync(bin)) return 'NoSignTool';
  const tool = readdirSync(bin).filter(name => /^10\.0\.\d+\.\d+$/.test(name))
    .sort((a,b) => b.localeCompare(a, 'en', { numeric:true }))
    .map(name => join(bin, name, 'x64', 'signtool.exe')).find(existsSync);
  if (!tool) return 'NoSignTool';
  const check = spawnSync(tool, ['verify', '/pa', '/all', '/tw', file], {
    windowsHide: true, encoding: 'utf8', timeout: 90000,
  });
  if (check.error || check.status !== 0) return 'Unverified';
  // 발급 기관 및 타임스탬프 인증서와 실제 게시자를 구별한다. 파일명은 명령문에 삽입하지 않는다.
  const command = [
    "$ErrorActionPreference = 'Stop'",
    '$s = Get-AuthenticodeSignature -LiteralPath $env:SNAPPER_VERIFY_FILE',
    '@{status=$s.Status.ToString();signer=$s.SignerCertificate.Thumbprint;' +
      'timestamped=($null -ne $s.TimeStamperCertificate)} | ConvertTo-Json -Compress',
  ].join('; ');
  const ps = join(process.env.SystemRoot, 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe');
  const signature = spawnSync(ps, ['-NoProfile','-NonInteractive','-Command',command], {
    windowsHide: true, encoding: 'utf8', timeout: 90000, env: { ...process.env, SNAPPER_VERIFY_FILE: file },
  });
  if (signature.error || signature.status !== 0) return 'Unverified';
  try {
    return signatureStatus(JSON.parse(signature.stdout.trim()), thumbprint);
  } catch {
    return 'Unverified';
  }
}

export function installerName(version) {
  return 'SnapperDrop_' + applicationVersion(version) + '_x64-setup.exe';
}

export function freshInstaller(file, started) {
  const info = lstatSync(file);
  if (!info.isFile() || !info.size || info.mtimeMs < started - 2000) {
    throw Error('이번 빌드에서 생성한 설치 파일이 없습니다.');
  }
  return info.size;
}

// 개발용 PNG의 일부라도 실행 파일에 포함된 경우 후보 생성을 멈춘다.
export async function checkSamples(file, samples) {
  const length = 128;
  if (!samples.length || samples.some(data => data.length < length * 2)) throw Error('시료를 확인하세요.');
  const markers = samples.map(data => data.subarray(length, length * 2));
  let tail = Buffer.alloc(0);
  for await (const chunk of createReadStream(file)) {
    const data = Buffer.concat([tail, chunk]);
    if (markers.some(marker => data.includes(marker))) throw Error('실행 파일에 개발용 PNG가 남아 있습니다.');
    tail = data.subarray(-length + 1);
  }
}

export function json(path) {
  return JSON.parse(readFileSync(path, 'utf8').replace(/^\uFEFF/, ''));
}
