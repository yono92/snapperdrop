// 컴파일된 Svelte 화면을 Node 메모리에서 시험한다. 창, 화면 캡처와 클립보드는 사용하지 않는다.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { runInNewContext } from 'node:vm';
import { createRequire } from 'node:module';
import { setTimeout as wait } from 'node:timers/promises';
import * as dom from 'linkedom/worker';
import { compilePreview, demoPage } from './build.mjs';
const {createCanvas,loadImage} = createRequire(import.meta.url)('@napi-rs/canvas');

const preview = await compilePreview('.tools/ui');
const markup = await readFile(preview, 'utf8');
const code = markup.split('<script>')[1].split('</script>')[0];
const demo = await readFile(await demoPage(preview, '.tools/ui'), 'utf8');
assert.match(demo, /connect-src 'none'/);
assert.doesNotMatch(demo, /<!--(?:APP_|LOGO|VERSION)|<script src=|<link rel="stylesheet"/);
assert.equal(demo.split('<script>')[1].split('</script>')[0], code);

function environment(search) {
  const { window } = dom.parseHTML(search.includes('preview-file') ? demo :
    '<html lang="ko"><head></head><body><div id="app"></div></body></html>');
  const { document } = window;
  // LinkeDOM은 버블링 시 리스너의 this를 원래 target으로 설정한다.
  // 브라우저처럼 위임한 루트에 this를 연결한다.
  for (const root of [document, document.getElementById('app')]) {
    const listen = root.addEventListener.bind(root);
    root.addEventListener = (event, callback, options) => listen(event,
      typeof callback === 'function' ? callback.bind(root) : callback, options);
  }
  // Svelte는 Node.prototype의 getter를 읽는다. 이 DOM은 구체 노드별로 getter를 구현한다.
  class TestNode extends dom.Node {
    get firstChild() { return Reflect.get(this, 'firstChild'); }
    get nextSibling() { return Reflect.get(this, 'nextSibling'); }
    static [Symbol.hasInstance](value) { return value instanceof dom.Node; }
  }
  const matchMedia = () => ({ matches: true });
  const intervals = new Set();
  const timers = new Set();
  const timer = (cb, ms) => {
    const id = setTimeout(cb, ms);
    timers.add(id);
    return id;
  };
  const scaled = search.includes('scaled');
  const rendered = [];
  class TestCanvas {
    constructor(w,h) { this.canvas = createCanvas(w,h); }
    getContext(kind) { return this.canvas.getContext(kind); }
    async convertToBlob() {
      const png = this.canvas.toBuffer('image/png');
      rendered.push({png,width:this.canvas.width,height:this.canvas.height});
      return new Blob([png],{type:'image/png'});
    }
  }
  const bitmap = async blob => {
    const value = await loadImage(Buffer.from(await blob.arrayBuffer()));
    value.close = () => {};
    return value;
  };
  Object.assign(window, { matchMedia, devicePixelRatio: scaled ? 1.5 : 1,
    __SNAPPER_DISPLAY__: scaled ? { grid: [1366, 768, 1366, 768], scale: 1.5 } : undefined });
  const globals = {
    OffscreenCanvas:TestCanvas, createImageBitmap:bitmap,
    ...dom, window, document, Node: TestNode, console, matchMedia, performance,
    getComputedStyle: () => ({ opacity: '1', transform: 'none', display: 'block' }),
    location: { search }, navigator: { userAgent: 'DOM test' }, crypto: globalThis.crypto,
    atob, btoa, structuredClone, URL, URLSearchParams, TextEncoder, TextDecoder, Blob, queueMicrotask,
    requestAnimationFrame: cb => timer(() => cb(performance.now()), 16),
    cancelAnimationFrame: clearTimeout, setTimeout: timer, clearTimeout,
    setInterval(cb, ms) {
      const id = setInterval(cb, ms);
      intervals.add(id);
      return id;
    },
    clearInterval,
  };
  runInNewContext(code, globals, { filename: 'card.js', timeout: 5000 });
  const buttons = () => [...document.querySelectorAll('button')];
  const label = node => node.textContent.replace(/\s+/g, ' ').trim();
  const find = name => buttons().find(node => node.getAttribute('aria-label') === name) ??
    buttons().find(node => label(node) === name) ?? buttons().find(node => label(node).includes(name));
  return {
    window, document, find, rendered,
    async click(name) {
      const button = find(name);
      assert.ok(button, '버튼 없음 · ' + name);
      assert.equal(button.disabled, false, '사용 불가 · ' + name);
      button.click();
      await wait(0);
    },
    photos: () => document.querySelectorAll('button.photo').length,
    calls: command => Array.from(window.testCalls).filter(call => call.cmd === command),
    close() {
      for (const timer of intervals) clearInterval(timer);
      for (const timer of timers) clearTimeout(timer);
      for (const img of document.querySelectorAll('img[src^="blob:"]')) URL.revokeObjectURL(img.src);
    },
  };
}

async function run(search, check) {
  const ui = environment(search);
  try {
    await wait(0);
    if (!search.includes('overlay')) assert.equal(ui.calls('card_ready').length, 1);
    await check(ui);
    console.log('통과 · ' + (search || '첫 실행'));
  } finally { ui.close(); }
}

await run('', async ({ click, photos, calls, document }) => {
  assert.equal(photos(), 0);
  assert.equal(calls('begin_capture').length, 0);
  assert.ok(document.body.textContent.includes('찍고, 끌어다 놓으면 끝.'));
  await click('영역 캡처');
  assert.equal(photos(), 1);
  assert.deepEqual(calls('begin_capture')[0].args, { mode: 'new' });
  await click('한 장 더');
  assert.equal(photos(), 2);
  assert.equal(calls('begin_capture')[1].args.mode, 'append');
  assert.equal(calls('copy_photo').length, 0);
  await click('카드 닫기');
  assert.equal(calls('hide_card').length, 1);
  assert.equal(calls('quit_app').length, 0);
});

await run('?count=3&jobs=5', async ({ click, photos, calls, find, document }) => {
  assert.equal(photos(), 3);
  assert.equal(calls('read_thumbnail').length, 3);
  assert.ok(find('3장 모두 끌기'));
  await click('02번 사진 복사');
  assert.equal(calls('copy_photo')[0].args.photoId, 'p3-1');
  await click('02번 사진 빼기');
  assert.equal(photos(), 2);
  assert.ok(find('2장 모두 끌기'));
  await click('최근');
  assert.equal(document.querySelectorAll('ol li').length, 5);
  await click('사진 1장');
  assert.equal(photos(), 1);
  assert.equal(find('2장 모두 끌기'), undefined);
  await click('기록에서 지우기');
  await click('취소');
  assert.equal(calls('forget_job').length, 0);
  await click('기록에서 지우기');
  await click('지우기');
  assert.equal(calls('forget_job').length, 1);
  assert.equal(photos(), 2);
});

await run('?count=5&conflict', async ({ click, calls, photos, find, document }) => {
  assert.equal(photos(), 5);
  assert.equal(find('5장 가득 참').disabled, true);
  await click('단축키와 실행 설정');
  await click('Ctrl+Shift+F7 사용');
  assert.deepEqual(calls('try_shortcut')[0].args, { action: 'capture' });
  assert.equal(document.querySelector('kbd').textContent, 'Ctrl+Shift+F7');
  await click('SnapperDrop 종료');
  assert.equal(calls('quit_app').length, 0);
  await click('종료하기');
  assert.equal(calls('quit_app').length, 1);
});

await run('?overlay', async ({ window, calls }) => {
  assert.equal(calls('get_snapshot').length, 0);
  window.dispatchEvent(Object.assign(new dom.Event('keydown'), { key: 'Escape' }));
  await wait(0);
  assert.deepEqual(calls('cancel_region').map(c => c.args), [{ requestId: 23 }]);
  assert.equal(calls('submit_region').length, 0);
});

function pointer(type, x, y) {
  return Object.assign(new dom.Event(type, { bubbles: true, cancelable: true }), {
    isPrimary: true, pointerId: 1, clientX: x, clientY: y,
    button: 0, buttons: type === 'pointerup' ? 0 : 1,
  });
}

function capturePointer(element) {
  let active;
  element.setPointerCapture = id => { active = id; };
  element.hasPointerCapture = id => id === active;
  element.releasePointerCapture = () => { active = undefined; };
}

await run('?count=3', async ({ document, calls, photos }) => {
  for (const element of [document.querySelectorAll('.photo')[1], document.querySelector('.bundle')]) {
    capturePointer(element);
    element.dispatchEvent(pointer('pointerdown', 90, 40));
    element.dispatchEvent(pointer('pointermove', 100, 50));
    element.dispatchEvent(pointer('pointermove', 130, 50));
    await wait(0);
    assert.equal(photos(), 3);
    assert.ok(document.body.textContent.includes('취소'));
  }
  assert.deepEqual(calls('start_drag').map(c => c.args.photoIds), [
    ['p3-1'], ['p2-0', 'p3-1', 'p4-2'],
  ]);
  assert.equal(calls('copy_photo').length, 0);
});

await run('?overlay&region', async ({ window, document, calls }) => {
  const surface = document.querySelector('.surface');
  capturePointer(surface);
  Object.defineProperties(surface, { clientWidth: { value: 200 }, clientHeight: { value: 100 } });
  window.dispatchEvent(pointer('pointerdown', 165, 77));
  window.dispatchEvent(pointer('pointermove', 3, 7));
  window.dispatchEvent(pointer('pointerup', 3, 7));
  window.dispatchEvent(pointer('pointerup', 1, 5));
  await wait(0);
  assert.deepEqual(calls('submit_region').map(c => c.args), [
    { requestId: 23, rect: { x1: 165, y1: 77, x2: 3, y2: 7 } },
  ]);
  assert.equal(calls('cancel_region').length, 0);
});

await run('?overlay&scaled', async ({ window, document, calls }) => {
  const surface = document.querySelector('.surface');
  capturePointer(surface);
  Object.defineProperties(surface, { clientWidth: { value: 911 }, clientHeight: { value: 512 } });
  window.dispatchEvent(pointer('pointerdown', 0, 0));
  window.dispatchEvent(pointer('pointermove', 912, 514));
  await wait(0);
  assert.equal(document.querySelector('.guide b').textContent, '1366 × 768 px');
  window.dispatchEvent(pointer('pointerup', 912, 514));
  await wait(0);
  assert.deepEqual(calls('submit_region').map(c => c.args), [
    { requestId: 23, rect: { x1: 0, y1: 0, x2: 1366 / 1.5, y2: 512 } },
  ]);
  assert.equal(calls('cancel_region').length, 0);
});

for (const reason of ['lostpointercapture', 'pointercancel', 'blur', 'capture-error', 'scale-change']) {
  await run('?overlay&' + reason, async ({ window, document, calls }) => {
    const surface = document.querySelector('.surface');
    capturePointer(surface);
    if (reason === 'capture-error') surface.setPointerCapture = () => { throw Error('lost'); };
    window.dispatchEvent(pointer('pointerdown', 100, 100));
    if (reason === 'scale-change') window.devicePixelRatio = 1.25;
    else if (reason !== 'capture-error') window.dispatchEvent(pointer(reason, 50, 50));
    window.dispatchEvent(pointer('pointerup', 150, 150));
    await wait(0);
    assert.equal(calls('cancel_region').length, 1);
    assert.equal(calls('submit_region').length, 0);
  });
}

await run('?count=1&incoming', async ({ window, photos, calls }) => {
  const transfer = { dropEffect: 'copy' };
  for (const type of ['dragover', 'drop']) {
    const event = Object.assign(new window.Event(type, { cancelable: true }), { dataTransfer: transfer });
    window.dispatchEvent(event);
    assert.ok(event.defaultPrevented);
  }
  assert.equal(transfer.dropEffect, 'none');
  assert.equal(photos(), 1);
  assert.equal(calls('start_drag').length + calls('begin_capture').length, 0);
});

await run('?count=1&remove', async ({ document, click, calls, photos }) => {
  await click('01번 사진 빼기');
  assert.ok(document.body.textContent.includes('마지막 사진을 뺄까요?'));
  await click('취소');
  assert.equal(photos(), 1);
  assert.equal(calls('remove_photo').length, 0);
  await click('01번 사진 빼기');
  await click('사진 빼기');
  assert.deepEqual(calls('remove_photo').map(c => c.args), [
    { jobId: 'j1', revision: 1, photoId: 'p2-0' },
  ]);
  assert.equal(calls('forget_job').length, 0);
  assert.equal(photos(), 0);
  await click('최근');
  assert.equal(document.querySelectorAll('ol li').length, 0);
});

await run('?preview-file', async ({ document, click, photos, calls }) => {
  assert.equal(photos(), 3);
  assert.equal(document.querySelectorAll('[data-scene]').length, 4);
  assert.equal(document.querySelector('[aria-pressed="true"]').textContent, '세 장 묶음');
  await click('02번 사진 복사');
  assert.match(document.getElementById('preview-status').textContent, /클립보드는 그대로/);
  await click('카드 닫기');
  assert.equal(document.getElementById('app').hidden, true);
  await click('카드 다시 열기');
  assert.equal(document.getElementById('app').hidden, false);
  assert.equal(photos(), 3);
  assert.equal(calls('begin_capture').length, 0);
});

await run('?count=3&updates=plain&no-tray', async ({ window, document, click, calls, find, photos }) => {
  assert.equal(calls('check_update').length, 0);
  assert.equal(calls('set_update_checks').length, 0);
  await click('단축키와 실행 설정');
  await click('업데이트 설정');
  await click('업데이트 확인');
  assert.equal(calls('check_update').length, 1);
  assert.equal(calls('download_update').length, 0);
  assert.match(document.querySelector('.notes p').textContent, /<b>테스트<\/b>/);
  assert.equal(document.querySelector('.notes p b, .notes a'), null);
  await click('다운로드');
  assert.match(document.body.textContent, /25%/);
  assert.equal(calls('install_update').length, 0);
  await click('다운로드 취소');
  const cancelled = calls('cancel_update')[0].args;
  assert.deepEqual(cancelled, calls('download_update')[0].args);
  await click('다운로드');
  assert.notEqual(calls('download_update')[1].args.attemptId, cancelled.attemptId);
  await window.testUpdates.ready();
  await wait(0);
  await click('설치 검토');
  assert.match(document.body.textContent, /최근 캡처 목록이 비워집니다/);
  window.dispatchEvent(Object.assign(new dom.Event('keydown'), {key:'Escape'}));
  await wait(0);
  assert.equal(find('설치하고 다시 시작'), undefined);
  await click('나중에');
  assert.equal(calls('cancel_update').length, 2);
  await click('설정 닫기');
  assert.equal(photos(), 3);
  assert.equal(calls('install_update').length, 0);
  assert.equal(calls('quit_app').length, 0);
});

await run('?count=3&updates=auto', async ({ window, calls, click, photos, document }) => {
  await window.testUpdates.offer();
  await wait(0);
  assert.equal(document.querySelector('[aria-label="SnapperDrop 업데이트"]'), null);
  assert.equal(photos(), 3);
  await window.testUpdates.tray();
  await wait(0);
  await click('자동으로 새 버전 확인');
  assert.deepEqual(calls('set_update_checks')[0].args, {enabled:true});
  await click('다운로드');
  await click('설정 닫기');
  await click('한 장 더');
  assert.equal(photos(), 4);
  await window.testUpdates.ready();
  await wait(0);
  assert.equal(photos(), 4);
  assert.equal(calls('install_update').length, 0);
  assert.equal(calls('copy_photo').length, 0);
  assert.equal(calls('quit_app').length, 0);
});

for (const [scenario,expected] of [
  ['busy','진행 중인 작업'], ['withdrawn','철회'], ['recovery','복구'],
]) {
  await run('?count=3&updates=' + scenario, async ({window, calls, click, document, photos}) => {
    await window.testUpdates.tray();
    await wait(0);
    await click('다운로드');
    await window.testUpdates.ready();
    await wait(0);
    await click('설치 검토');
    await click('설치하고 다시 시작');
    assert.ok(document.body.textContent.includes(expected));
    const attempt = calls('download_update')[0].args;
    assert.deepEqual(Object.keys(attempt), ['attemptId']);
    assert.deepEqual(calls('install_update').map(c => c.args), [{...attempt,confirmRestart:true}]);
    assert.equal(calls('quit_app').length, 0);
    assert.equal(document.querySelector('.notice'), null);
    await click('설정 닫기');
    assert.equal(photos(), 3);
  });
}

await run('?count=1&updates=offline', async ({click, calls, photos, document}) => {
  await click('단축키와 실행 설정');
  await click('업데이트 설정');
  await click('업데이트 확인');
  assert.match(document.body.textContent, /인터넷 연결/);
  await click('다시 확인');
  assert.deepEqual(calls('check_update').map(c => c.args), [{},{}]);
  await click('설정 닫기');
  await click('한 장 더');
  assert.equal(photos(), 2);
});

async function waitForLabel(document, text) {
  const end = Date.now() + 5000;
  while (!document.querySelector('[aria-label="SnapperDrop 업데이트"]')?.textContent.includes(text)) {
    if (Date.now() >= end) throw Error('화면 변경 시간 초과 · '+text);
    await wait(25);
  }
}

await run('?preview-file&install', async ({click, document, calls}) => {
  await click('업데이트 체험');
  await waitForLabel(document, '새 버전을 사용할 수 있어요');
  await click('다운로드');
  await waitForLabel(document, '설치 검토');
  await click('설치 검토');
  await click('설치하고 다시 시작');
  await waitForLabel(document, '업데이트 완료');
  assert.match(document.body.textContent, /업데이트 완료/);
  assert.match(document.getElementById('preview-status').textContent, /체험 완료/);
  assert.equal(calls('install_update').length, 1);
  assert.equal(calls('quit_app').length, 0);
  await click('설정 닫기');
  assert.ok(document.body.textContent.includes('찍고, 끌어다 놓으면 끝.'));
});

async function untilResult(ui) {
  const end = Date.now()+8000;
  while (!ui.find('원본으로') || ui.find('원본으로').disabled) {
    if (Date.now() >= end || ui.document.querySelector('footer')?.textContent.includes('연결할 수 없')) {
      throw Error('결과 생성 실패 · '+ui.document.querySelector('footer')?.textContent);
    }
    await wait(20);
  }
}
async function pixels(png) {
  const bitmap = await loadImage(png);
  const ctx = createCanvas(bitmap.width,bitmap.height).getContext('2d');
  ctx.drawImage(bitmap,0,0);
  return ctx;
}

await run('?count=3&editor=mask', async ui => {
  const {click,document,find,calls,photos,rendered} = ui;
  await click('사진 편집');
  await click('2번 사진만 편집');
  await click('가리기');
  assert.equal(find('결과 만들기').disabled,true);
  const area = find('가리기 위치 선택');
  capturePointer(area);
  area.getBoundingClientRect = () => ({left:0,top:0,width:285,height:190});
  for (const type of ['pointercancel','lostpointercapture']) {
    area.dispatchEvent(pointer('pointerdown',10,15));
    area.dispatchEvent(pointer('pointermove',150,110));
    area.dispatchEvent(pointer(type,150,110));
    area.dispatchEvent(pointer('pointerup',150,110));
    await wait(0);
    assert.equal(find('결과 만들기').disabled,true);
  }
  area.dispatchEvent(pointer('pointerdown',150,110));
  area.dispatchEvent(pointer('pointerup',10,15));
  await wait(0);
  await click('실행 취소');
  assert.equal(find('결과 만들기').disabled,true);
  await click('다시 실행');
  await click('가로 합치기');
  await click('취소');
  await click('결과 만들기');
  await untilResult(ui);
  assert.equal(photos(),1);
  assert.equal(calls('copy_photo').length,0);
  assert.equal(calls('start_drag').length,0);
  assert.deepEqual(calls('compose_photo')[0].args,{jobId:'j1',revision:1,layout:'single',
    photoIds:['p3-1'],marks:[{kind:'mask',x1:40,y1:60,x2:600,y2:440}]});
  assert.equal(rendered.length,1);
  const result = await pixels(rendered[0].png);
  const source = await pixels(await readFile('tests/fixtures/SnapperDrop-test-02.png'));
  assert.equal(rendered[0].width,1140);
  assert.equal(rendered[0].height,760);
  const a = result.getImageData(0,0,1140,760).data;
  const b = source.getImageData(0,0,1140,760).data;
  const cover=[23,37,43,255];
  for (let y=0;y<760;y++) for (let x=0;x<1140;x++) {
    const covered = x>=40 && x<600 && y>=60 && y<440;
    for (let n=0;n<4;n++) {
      const i=(y*1140+x)*4+n;
      if (a[i] !== (covered ? cover[n] : b[i])) throw Error('가림 경계와 원본 색상 대조 실패');
    }
  }
  await click('01번 사진 복사');
  assert.equal(calls('copy_photo')[0].args.photoId, 'result-j1-2');
  await click('최근');
  assert.equal(document.querySelectorAll('ol li').length,1);
  await click('편집 사진 1장');
  assert.equal(photos(),1);
  const output = document.querySelector('button.photo');
  capturePointer(output);
  output.dispatchEvent(pointer('pointerdown',10,30));
  output.dispatchEvent(pointer('pointermove',50,31));
  await wait(0);
  assert.deepEqual(calls('start_drag')[0].args.photoIds,['result-j1-2']);
  await click('원본으로');
  assert.ok(document.querySelector('.confirm').textContent.includes('가린 내용'));
  await click('취소');
  assert.equal(calls('restore_photos').length,0);
  await click('원본으로');
  await click('원본 보기');
  assert.deepEqual(calls('restore_photos')[0].args,{jobId:'j1',revision:2,confirmReveal:true});
  assert.equal(photos(),3);
  assert.ok(find('3장 모두 끌기'));
});

await run('?count=1&editor=keys&edit-fail', async ui => {
  const {click,find,calls,document,rendered} = ui;
  await click('사진 편집');
  const area = find('화살표 위치 선택');
  for (const key of ['Enter','ArrowRight','ArrowRight','ArrowDown','Enter']) {
    area.dispatchEvent(Object.assign(new dom.Event('keydown',{bubbles:true,cancelable:true}),{key}));
    await wait(0);
  }
  assert.equal(document.querySelectorAll('polygon').length,1);
  await click('결과 만들기');
  assert.equal(rendered.length,0);
  assert.match(document.querySelector('footer').textContent,/저장 공간/);
  await click('결과 만들기');
  await untilResult(ui);
  assert.equal(calls('compose_photo').length,2);
  assert.deepEqual(calls('compose_photo')[1].args.marks,[{kind:'arrow',x1:540,y1:360,x2:576,y2:378}]);
  const ctx = await pixels(rendered[0].png);
  assert.deepEqual([...ctx.getImageData(548,364,1,1).data],[239,70,45,255]);
  assert.equal(calls('copy_photo').length,0);
  assert.equal(calls('start_drag').length,0);
});

await run('?count=3&editor=points', async ({window,click,find,calls,photos,document}) => {
  await click('사진 편집');
  const area = find('화살표 위치 선택');
  capturePointer(area);
  area.getBoundingClientRect = () => ({left:0,top:0,width:270,height:180});
  const press = (x,y) => {
    area.dispatchEvent(pointer('pointerdown',x,y));
    area.dispatchEvent(pointer('pointerup',x,y));
    area.dispatchEvent(pointer('lostpointercapture',x,y));
  };
  press(5,10);
  press(76,121);
  await wait(0);
  assert.equal(document.querySelectorAll('polygon').length,1);
  await click('2번 사진만 편집');
  await click('바꾸기');
  assert.equal(document.querySelectorAll('polygon').length,0);
  assert.equal(find('결과 만들기').disabled,true);
  press(35,27);
  window.dispatchEvent(new dom.Event('blur'));
  await wait(0);
  assert.equal(find('결과 만들기').disabled,true);
  await click('편집 취소');
  assert.equal(photos(),3);
  for (const name of ['compose_photo','start_drag','copy_photo','restore_photos']) {
    assert.equal(calls(name).length,0);
  }
});

for (const n of [2,3,5]) {
  for (const axis of ['vertical','horizontal']) {
    await run('?count='+n+'&editor='+axis, async ui => {
      const {click,rendered,calls,photos,find} = ui;
      await click('사진 편집');
      await click(axis==='vertical' ? '세로 합치기' : '가로 합치기');
      await click('결과 만들기');
      await untilResult(ui);
      assert.equal(photos(),1);
      assert.equal(find('01번 사진 빼기'),undefined);
      const request = calls('compose_photo')[0].args;
      assert.equal(request.layout,axis);
      assert.deepEqual(request.marks,[]);
      assert.deepEqual(request.photoIds,Array.from({length:n},(_,i)=>'p'+(i+2)+'-'+i));
      const {width,height,png} = rendered[0];
      const total = n*(n-1)/2;
      assert.equal(width,axis==='vertical'?1080+60*(n-1):1080*n+60*total);
      assert.equal(height,axis==='horizontal'?720+40*(n-1):720*n+40*total);
      const ctx = await pixels(png);
      let x=0,y=0;
      for (let i=0;i<n;i++) {
        const w = 1080+i*60, h = 720+i*40;
        const src = await pixels(await readFile('tests/fixtures/SnapperDrop-test-0'+(i+1)+'.png'));
        const input = src.getImageData(0,0,w,h).data;
        const region = ctx.getImageData(x,y,w,h).data;
        assert.ok(Buffer.from(input.buffer).equals(Buffer.from(region.buffer)), '원본 픽셀 또는 배치가 다릅니다.');
        const margin = axis==='vertical' ? [x+w,y,width-w,h] : [x,y+h,w,height-h];
        if (margin[2] && margin[3]) assert.ok(ctx.getImageData(...margin).data.every(byte=>byte===255));
        if (axis==='vertical') y+=h;
        else x+=w;
      }
      await click('원본으로');
      await click('원본 보기');
      assert.equal(photos(),n);
      assert.ok(find(n+'장 모두 끌기'));
      assert.equal(calls('copy_photo').length,0);
      assert.equal(calls('start_drag').length,0);
    });
  }
}
