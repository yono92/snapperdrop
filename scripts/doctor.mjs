import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { release } from 'node:os';
import { join } from 'node:path';

let errors = 0;
function report(title, result, fix, optional = false) {
  if (result) {
    console.log('[확인]', title, result);
    return;
  }
  if (!optional) errors++;
  console.log(optional ? '[참고]' : '[필요]', title, '·', fix);
}

function run(program, args = []) {
  const result = spawnSync(program, args, { encoding: 'utf8', windowsHide: true, timeout: 15000 });
  return result.status === 0 ? result.stdout.trim() : '';
}

function atLeast(version, minimum) {
  const numbers = version?.split('.').map(Number);
  if (!numbers) return false;
  for (const [i, n] of minimum.entries()) {
    if (!Number.isFinite(numbers[i])) return false;
    if (numbers[i] !== n) return numbers[i] > n;
  }
  return true;
}

function directories(parent) {
  try { return readdirSync(parent, { withFileTypes: true }).filter(d => d.isDirectory()).map(d => d.name); }
  catch { return []; }
}

const windows = process.platform === 'win32';
const node = process.versions.node;
const major = Number(node.split('.')[0]);
report('Node.js', ((major === 22 && atLeast(node, [22, 12])) || major === 24 || major >= 26) && node,
  'Node.js 24 LTS 권장');
const npm = process.env.npm_config_user_agent?.match(/\bnpm\/(\d+\.\d+\.\d+)/)?.[1] ||
  (windows ? run('cmd.exe', ['/d', '/c', 'npm.cmd --version']) : run('npm', ['--version']));
report('npm', npm.match(/\d+\.\d+\.\d+/)?.[0], 'Node.js와 npm 설치 후 새 터미널에서 다시 확인');
const rust = run('rustc', ['-Vv']);
const version = rust.match(/rustc (\d+\.\d+\.\d+)/)?.[1];
const host = rust.match(/host: ([^\r\n]+)/)?.[1];
report('Rust', atLeast(version, [1, 94]) && version, 'rustup으로 안정판 Rust 1.94 이상 준비');
report('Cargo', run('cargo', ['--version']).match(/cargo (\S+)/)?.[1], 'Rust 설치 경로와 PATH 확인');
report('Clippy', run('cargo', ['clippy', '--version']).match(/clippy (\S+)/)?.[1], 'rustup component add clippy');
report('rustfmt', run('rustfmt', ['--version']).match(/rustfmt (\S+)/)?.[1], 'rustup component add rustfmt', true);
const git = run('git', ['--version']).match(/version (\S+)/)?.[1];
const gitPath = windows && existsSync(join(process.env.ProgramFiles, 'Git', 'cmd', 'git.exe'));
report('Git', git || (gitPath && '설치 경로 존재, 버전 조회 제한'), '설치와 실행 권한 확인', true);

if (windows) {
  const arch = 'x86_64-pc-windows-msvc';
  report('Windows 11 x64', process.arch === 'x64' && atLeast(release(), [10, 0, 22000]) && release(),
    '첫 Windows 후보는 x64 환경에서 빌드');
  report('Rust 호스트', host === arch && host, 'stable-x86_64-pc-windows-msvc 툴체인 확인');
  const base = process.env['ProgramFiles(x86)'] ?? process.env.ProgramFiles;
  const finder = join(base, 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
  const tools = run(finder, ['-latest', '-products', '*', '-requires',
    'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath']);
  const compiler = join(tools, 'VC', 'Tools', 'MSVC');
  const installed = tools && directories(compiler).sort().reverse().find(v =>
    ['cl.exe', 'link.exe'].every(f => existsSync(join(compiler, v, 'bin', 'Hostx64', 'x64', f))));
  report('MSVC x64', installed, 'Visual Studio Installer의 C++ 데스크톱 개발 도구 확인');
  const kits = process.env.WindowsSdkDir || join(base, 'Windows Kits', '10');
  const sdk = directories(join(kits, 'Include')).sort().reverse().find(v =>
    existsSync(join(kits, 'Include', v, 'um', 'Windows.h')) &&
    existsSync(join(kits, 'Lib', v, 'um', 'x64', 'kernel32.lib')) &&
    existsSync(join(kits, 'Lib', v, 'ucrt', 'x64', 'ucrt.lib')) &&
    existsSync(join(kits, 'bin', v, 'x64', 'rc.exe')));
  report('Windows SDK', sdk, 'Windows 10 또는 11 SDK의 헤더·라이브러리·리소스 컴파일러 확인');
  const runtimePath = 'Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  const runtime = ['HKLM\\SOFTWARE\\WOW6432Node', 'HKCU\\Software']
    .map(key => run('reg.exe', ['query', key + '\\' + runtimePath, '/v', 'pv']))
    .map(line => line.match(/REG_SZ\s+(\d+(?:\.\d+){3})/)?.[1])
    .find(version => version && version !== '0.0.0.0') ||
    directories(join(base, 'Microsoft', 'EdgeWebView', 'Application')).find(v =>
      existsSync(join(base, 'Microsoft', 'EdgeWebView', 'Application', v, 'msedgewebview2.exe')));
  report('WebView2 Runtime', runtime, 'Microsoft Evergreen Runtime 설치 확인');
} else if (process.platform === 'darwin') {
  report('Apple 개발 도구', run('xcode-select', ['-p']) && '설치됨', 'Xcode Command Line Tools 확인');
} else if (process.platform === 'linux') {
  for (const dependency of ['webkit2gtk-4.1', 'gtk+-3.0', 'x11', 'xcb', 'libpipewire-0.3']) {
    report(dependency, run('pkg-config', ['--modversion', dependency]), '배포판의 개발 헤더와 pkg-config 확인');
  }
}

for (const lock of ['package-lock.json', 'src-tauri/Cargo.lock']) {
  report(lock, existsSync(lock) && '존재', '첫 의존성 해석 후 생성하고 버전 관리에 포함', true);
}
console.log(errors ? '필수 도구 ' + errors + '개를 준비한 뒤 다시 검사하세요.' : '기본 개발 도구 확인 완료');
process.exitCode = errors ? 1 : 0;
