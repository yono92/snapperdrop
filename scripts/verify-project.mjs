import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkNodeLock } from './release-tools.mjs';
import { loadChannels } from './update-channel.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const read = path => readFileSync(resolve(root, path), 'utf8');
const json = path => JSON.parse(read(path));
const sorted = list => [...list].sort();
const array = (source, regex) => [...source.matchAll(regex)].map(match => match[1]);
const pkg = json('package.json');
const tauri = json('src-tauri/tauri.conf.json');
const cargo = read('src-tauri/Cargo.toml');
const build = read('src-tauri/build.rs');
assert.match(cargo, /^default\s*=\s*\["shell-tauri"\]/m);
const icedFeatures = cargo.match(/^shell-iced\s*=\s*(\[.*\])$/m);
assert.ok(icedFeatures);
assert.deepEqual(sorted(JSON.parse(icedFeatures[1])),
  ['dep:arboard', 'dep:iced', 'dep:tray-icon', 'dep:windows-sys', 'dep:xcap', 'window-capture']);
for (const dep of ['tauri', 'tauri-build', 'iced', 'tauri-plugin-updater']) {
  assert.match(cargo, new RegExp(`^${dep}\\s*=\\s*\\{[^}]*optional\\s*=\\s*true`, 'm'));
}
assert.match(build, /#\[cfg\(feature = "shell-tauri"\)\]\s+fn configure_tauri/);
assert.match(build, /#\[cfg\(feature = "shell-iced"\)\]\s+assert!\(!test && !prod/);
console.log('통과 · 기본 Tauri 호스트와 Iced 시험 빌드 분리');
const version = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
assert.equal(pkg.version, version);
assert.equal(tauri.version, version);
assert.equal(tauri.identifier, 'app.snapperdrop.desktop');
assert.equal(tauri.build.frontendDist, '../dist');
assert.equal(tauri.bundle.active, true);
assert.equal(tauri.app.windows.length, 1);
assert.equal(tauri.app.windows[0].label, 'card');
assert.equal(tauri.app.windows[0].create, false);
assert.equal(tauri.app.windows[0].dragDropEnabled, false);
assert.equal(tauri.app.withGlobalTauri ?? false, false);
assert.match(tauri.app.security.csp, /connect-src 'self' ipc: http:\/\/ipc\.localhost;/);
assert.doesNotMatch(tauri.app.security.csp, /unsafe-eval|https:|\*/);
assert.deepEqual(sorted(tauri.app.security.capabilities), ['card', 'selection']);
for (const path of [...tauri.bundle.icon, 'icons/tray.png', 'icons/icon.png']) {
  assert.ok(statSync(resolve(root, 'src-tauri', path)).size > 0, path);
}

const winConfig = json('src-tauri/tauri.windows.conf.json');
const windows = winConfig.bundle;
assert.equal(windows.createUpdaterArtifacts, false);
assert.equal(windows.windows.allowDowngrades, false);
assert.deepEqual(winConfig.app, { security: { capabilities:['card','selection','updates'] } });
for (const cfg of [tauri, winConfig, json('src-tauri/tauri.macos.conf.json'), json('src-tauri/tauri.linux.conf.json')]) {
  assert.equal(cfg.plugins?.updater, undefined);
  assert.ok(!cfg.bundle?.createUpdaterArtifacts);
}
loadChannels();
assert.match(cargo, /tauri-plugin-updater\s*=\s*\{\s*version\s*=\s*"=2\.14\.1"/);
assert.deepEqual(windows.targets, ['nsis']);
assert.equal(windows.windows.nsis.installMode, 'currentUser');
assert.equal(windows.windows.webviewInstallMode.type, 'offlineInstaller');
const linux = json('src-tauri/tauri.linux.conf.json').bundle.linux;
for (const type of ['deb','rpm']) {
  const desktop = read('src-tauri/' + linux[type].desktopTemplate);
  assert.match(desktop, /^Actions=Capture;Recent;$/m);
  assert.deepEqual(array(desktop, /^Exec=\{\{exec\}\} (--\w+)$/gm), ['--capture', '--recent']);
}
assert.ok(json('src-tauri/tauri.macos.conf.json').app.macOSPrivateApi);
console.log('통과 · 버전과 패키지 설정', version);

const permissions = {
  card: [
    'get_snapshot', 'read_thumbnail', 'start_drag', 'hide_card', 'begin_capture', 'copy_photo',
    'show_recent', 'remove_photo', 'forget_job', 'card_ready', 'desktop_status', 'try_shortcut', 'quit_app',
    'compose_photo', 'restore_photos',
  ],
  selection: ['submit_region', 'cancel_region'],
  updates: ['get_update_status', 'check_update', 'set_update_checks', 'download_update',
    'cancel_update', 'install_update'],
};
assert.deepEqual(sorted(readdirSync(resolve(root,'src-tauri/capabilities'))),
  sorted(Object.keys(permissions).map(name=>name+'.json')));
for (const [name, commands] of Object.entries(permissions)) {
  const config = json('src-tauri/capabilities/' + name + '.json');
  assert.deepEqual(config.windows, [name === 'selection' ? 'selection-*' : 'card']);
  assert.equal(config.identifier, name);
  if (name === 'updates') assert.deepEqual(config.platforms, ['windows']);
  assert.equal(config.local, true);
  assert.equal(config.remote, undefined);
  assert.equal(config.webviews, undefined);
  const list = commands.map(c => 'allow-' + c.replaceAll('_', '-'));
  if (name === 'card') list.push('core:event:allow-listen', 'core:event:allow-unlisten');
  assert.deepEqual(sorted(config.permissions), sorted(list), name + ' 창 권한을 확인하세요.');
}

const expected = sorted(Object.values(permissions).flat());
const handlers = read('src-tauri/src/lib.rs');
const service = read('src-tauri/src/commands.rs');
const frontend = read('src/lib/ipc/index.ts') + '\n' + read('src/lib/ipc/update.ts');
for (const name of readdirSync(resolve(root,'src'),{recursive:true})) {
  if (!/\.(?:svelte|ts)$/.test(name) || /\.test\.ts$/.test(name)) continue;
  const source = read('src/'+name);
  assert.doesNotMatch(source, /plugin:updater|@tauri-apps\/plugin-|\b(?:fetch|WebSocket|XMLHttpRequest|sendBeacon)\s*\(/, name);
  if (!/^lib\/ipc\/(?:index|update)\.ts$/.test(name.replaceAll('\\','/'))) {
    assert.doesNotMatch(source, /@tauri-apps\/api\/core|\binvoke\s*(?:<|\()/, name);
  }
}
const network = read('src-tauri/src/platform/update.rs');
assert.match(network, /\.https_only\(true\)\.no_proxy\(\)/);
assert.match(network, /\.redirect\(redirect::Policy::none\(\)\)\.referer\(false\)/);
assert.match(network, /\.user_agent\("SnapperDrop-Updater"\)/);
assert.doesNotMatch(network, /\.query\(\s*[^)\s]|\.(?:post|put|form|multipart|bearer_auth|basic_auth|cookie_store|danger_accept_invalid_certs)\s*\(|\b(?:println|eprintln|dbg|info|error|warn|debug|trace)!/);
assert.doesNotMatch(read('src-tauri/src/storage/update.rs').split('#[cfg(test)]')[0], /transfers-v1|\.png|Store::/);
assert.doesNotMatch(frontend, /plugin:|https?:\/\/|@tauri-apps\/plugin-(updater|shell|http)/);
const registered = array(handlers, /commands::([a-z_]+)/g);
const declared = array(read('src-tauri/build.rs').split('.commands(&[')[1].split(']);')[0], /"([a-z_]+)"/g);
const implemented = array(service, /#\[tauri::command\]\s+pub (?:async )?fn ([a-z_]+)\(/g);
const called = array(frontend, /\binvoke(?:<[^;]*?>)?\(\s*'([a-z_]+)'/g);
for (const list of [registered, declared, implemented, called]) assert.deepEqual(sorted(list), expected);
assert.match(handlers, /\.plugin\(tauri_plugin_single_instance::init/);
assert.ok(handlers.indexOf('tauri_plugin_single_instance') < handlers.indexOf('tauri_plugin_clipboard_manager'));
assert.doesNotMatch(service, /read_text\(|read_image\(|\b(?:PathBuf|OsString)\b/);
assert.doesNotMatch(frontend, /(?:path|uri)\s*:/i);
const drag = read('src-tauri/src/platform/drag.rs');
for (const file of ['platform/window.rs', 'app/capture.rs']) {
  const builder = read('src-tauri/src/' + file);
  assert.match(builder, /\.on_navigation\([\w:]*local_page\)/);
  assert.match(builder, /NewWindowResponse::Deny/);
}
assert.match(drag, /DragItem::Files/);
assert.match(drag, /DragMode::Copy/);
console.log('통과 ·', expected.length, '개 명령의 선언, 등록, 호출, 창별 권한');

const receiver = read('tests/receiver/receiver.js');
const hashes = array(receiver, /"hash":\s*"([a-f0-9]{64})"/g);
assert.equal(hashes.length, 5);
const fixtures = hashes.map((expected, i) => {
  const file = readFileSync(resolve(root, 'tests/fixtures/SnapperDrop-test-0' + (i+1) + '.png'));
  assert.equal(createHash('sha256').update(file).digest('hex'), expected);
  return file;
});
assert.match(read('tests/receiver/index.html'), /connect-src 'none'; form-action 'none'/);
assert.match(read('tests/region/index.html'), /connect-src 'none'; form-action 'none'/);
console.log('통과 · 5개 합성 PNG와 오프라인 수신 검사 기준값');

if (process.argv.includes('--locked')) {
  checkNodeLock(pkg, json('package-lock.json'));
  const rust = read('src-tauri/Cargo.lock');
  assert.ok(rust.includes('name = "snapperdrop"\nversion = "' + version + '"') ||
    rust.includes('name = "snapperdrop"\r\nversion = "' + version + '"'));
  console.log('통과 · 두 잠금 파일의 앱 버전과 npm 직접 의존성의 해석 결과');
}

if (process.argv.includes('--dist')) {
  assert.ok(existsSync(resolve(root, 'dist/index.html')));
  const files = readdirSync(resolve(root,'dist'), { recursive: true });
  const logo = readFileSync(resolve(root, 'assets/snapper.svg'));
  let logos = 0;
  for (const relative of files) {
    const path = resolve(root, 'dist', relative);
    if (!statSync(path).isFile()) continue;
    const name = relative.replaceAll('\\', '/');
    const data = readFileSync(path);
    if (name.endsWith('.svg')) {
      assert.ok(data.equals(logo), '배포용 SVG는 Snapper 아이콘만 허용합니다.');
      logos++;
    }
    assert.match(name, /^(?:index\.html|assets\/[\w.-]+\.(?:js|svg|css))$/);
    for (const fixture of fixtures) {
      assert.equal(data.includes(fixture), false);
      assert.equal(data.includes(fixture.toString('base64').slice(100, 195)), false);
    }
    assert.doesNotMatch(data.toString(), /testCalls|SnapperDrop-test-0|--fixtures=|data:image\//);
  }
  assert.equal(logos, 1, '배포 UI에 Snapper 아이콘이 한 개 필요합니다.');
  console.log('통과 · 배포 UI의 로컬 에셋과 시험 코드 분리');
}
