import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { compositions } from '../ui/composition-mock';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
const { createCanvas, loadImage, ImageData } = createRequire(import.meta.url)('@napi-rs/canvas');

// 실제 파일 입력·네이티브 드롭과 분리하여 선택, 내용 검증, 지연 시점을 시험한다.
let nodes;
let reads;
function fixture(id, suffix = id) {
  const bytes = readFileSync(new URL('../fixtures/SnapperDrop-test-0' + id + '.png', import.meta.url));
  const file = new File([bytes], 'SnapperDrop-test-0' + suffix + '.png', { type: 'image/png' });
  const read = file.arrayBuffer.bind(file);
  file.arrayBuffer = () => { reads++; return read(); };
  return file;
}

beforeEach(async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  vi.resetModules();
  reads = 0;
  const node = () => ({
    parentElement: {},
    addEventListener(type, handle) { this[type] = handle; },
    prepend(row) { this.row = row; },
    replaceChildren() { this.row = undefined; },
    value: '0',
  });
  nodes = Object.fromEntries(['files', 'results', 'status', 'count', 'basis', 'expected', 'delay', 'clear',
    'mask-case', 'scale', 'pieces', 'guide', 'instructions']
    .map(id => [id, node()]));
  vi.stubGlobal('document', {
    querySelector: selector => nodes[selector.slice(1)],
    createElement: node,
  });
  vi.stubGlobal('createImageBitmap', async blob => {
    const png = new DataView(await blob.arrayBuffer());
    return { width: png.getUint32(16), height: png.getUint32(20), close() {} };
  });
  await import('./reference.js');
  await import('./receiver.js');
});

afterEach(() => {
  delete globalThis.SnapperReference;
  delete globalThis.SnapperPattern;
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function receive(expected, files, seconds = 0) {
  nodes.expected.value = expected;
  nodes.delay.value = String(seconds);
  nodes.files.files = files;
  nodes.files.change();
}

test.each([
  ['1', [1]], ['2', [2]], ['all3', [3,1,2]], ['all5', [2,3,4,1,5]],
])('원본 해시·순번 일치 %s', async (expected, ids) => {
  receive(expected, ids.map(n => fixture(n)));
  await vi.advanceTimersByTimeAsync(1);
  await vi.waitFor(() => expect(nodes.results.row.className).toBe('pass'), { interval: 5 });
  expect(reads).toBe(ids.length);
});

test.each([30, 590, 610, 899])('%i초 전에 파일 내용을 읽지 않는다', async seconds => {
  receive('1', [fixture(1)], seconds);
  await vi.advanceTimersByTimeAsync(seconds * 1000 - 1);
  expect(reads).toBe(0);
  await vi.advanceTimersByTimeAsync(1);
  expect(reads).toBe(1);
  await vi.waitFor(() => expect(nodes.results.row.className).toBe('pass'), { interval: 5 });
});

test('899초 첫 읽기 예약이 900초 경계까지 밀리면 내용을 읽거나 성공·실패로 판정하지 않는다', async () => {
  const timer = vi.spyOn(performance,'now').mockReturnValue(0);
  try {
    receive('1',[fixture(1)],899);
    timer.mockReturnValue(900000);
    await vi.advanceTimersByTimeAsync(899000);
    expect(nodes.results.row.className).toBe('retry');
    expect(nodes.results.row.textContent).toContain('재시험');
    expect(nodes.status.textContent).toContain('0회 일치');
    expect(reads).toBe(0);
  } finally {
    timer.mockRestore();
  }
});

test('중복·잘못된 순번·누락·내용 훼손을 거부한다', async () => {
  for (const [expected, files] of [
    ['all3', [fixture(1), fixture(2), fixture(2)]],
    ['1', [fixture(1,3)]],
    ['all3', [fixture(1), fixture(2)]],
    ['1', [new File(['bad'], 'SnapperDrop-test-01.png')]],
  ]) {
    receive(expected, files);
    await vi.advanceTimersByTimeAsync(1);
    await vi.waitFor(() => expect(nodes.results.row.className).toBe('fail'), { interval: 5 });
  }
});

test('지우면 예약한 읽기와 기록을 함께 취소한다', async () => {
  receive('1', [fixture(1)], 30);
  nodes.clear.click();
  await vi.advanceTimersByTimeAsync(30000);
  expect(reads).toBe(0);
  expect(nodes.results.row).toBeUndefined();
});

test('두 번째를 빼면 세 번째 시료가 순번 02로 전달되어야 한다', async () => {
  for (const [photos, result] of [
    [[fixture(1), fixture(3, 2)], 'pass'],
    [[fixture(1), fixture(3)], 'fail'],
    [[fixture(1), fixture(2)], 'fail'],
  ]) {
    receive('edited', photos);
    await vi.advanceTimersByTimeAsync(1);
    await vi.waitFor(() => expect(nodes.results.row.className).toBe(result), { interval: 5 });
  }
});

test('순번이 맞아도 파일명의 묶음 키가 다르면 거부한다', async () => {
  receive('all2', [fixture(1), new File([fixture(2)], 'another-02.png')]);
  await vi.advanceTimersByTimeAsync(1);
  expect(nodes.results.row.className).toBe('fail');
  expect(nodes.results.row.textContent).toContain('서로 다른 묶음');
});

test('설치본 패턴은 지연 후 처음 읽고 가운데 제거 뒤 바뀐 순번을 검증한다', async () => {
  await import('../region/pattern.js');
  const { pattern } = globalThis.SnapperPattern;
  const { width, height } = pattern(1.25);
  nodes.basis.value = 'pattern';
  const png = (original, slot) => {
    const bytes = Uint8Array.from([
      137,80,78,71,13,10,26,10, 0,0,0,13,73,72,68,82,
      0,0,0,0,0,0,0,0,original,
    ]);
    const info = new DataView(bytes.buffer);
    info.setUint32(16, width);
    info.setUint32(20, height);
    return {
      name: 'SnapperDrop-demo-0' + slot + '.png',
      size: bytes.length,
      async arrayBuffer() { reads++; return bytes.buffer; },
    };
  };
  // 캔버스가 반환할 픽셀만 대체한다. 파일 선택, 보류와 패턴 비교는 실제 수신기 코드다.
  vi.stubGlobal('createImageBitmap', async blob => {
    const id = new Uint8Array(await blob.arrayBuffer()).at(-1);
    return { ...pattern(1.25, id), close() {} };
  });
  document.createElement = tag => {
    if (tag !== 'canvas') return {};
    let drawn;
    return { getContext: () => ({
      drawImage(bitmap) { drawn = bitmap; },
      getImageData() { return drawn; },
    }) };
  };
  receive('edited', [png(1, 1), png(3, 2)], 899);
  nodes.basis.value = 'sample';
  await vi.advanceTimersByTimeAsync(898999);
  expect(reads).toBe(0);
  await vi.advanceTimersByTimeAsync(1);
  await vi.waitFor(() => expect(nodes.results.row.className).toBe('pass'));
  expect(reads).toBe(2);
  nodes.basis.value = 'pattern';
  receive('edited', [png(1, 1), png(2, 2)]);
  await vi.advanceTimersByTimeAsync(1);
  await vi.waitFor(() => expect(nodes.results.row.className).toBe('fail'));
  expect(reads).toBe(4);
  delete globalThis.SnapperPattern;
});

async function rendered(mode, choice, scale, rects = [], alter) {
  await import('../region/pattern.js');
  const { pattern } = globalThis.SnapperPattern;
  nodes.basis.value = mode;
  nodes.scale.value = String(scale);
  const single = mode === 'mask';
  const option = single ? 'mask-case' : 'pieces';
  nodes[option].value = choice;
  nodes.basis.change();
  expect(nodes.guide.hidden).toBe(false);
  expect(nodes[option].parentElement.hidden).toBe(false);
  expect(nodes.expected.parentElement.hidden).toBe(true);
  expect(nodes.instructions.textContent).toContain(single ? 'Enter' : '합치세요');
  vi.stubGlobal('createImageBitmap', async blob => {
    const image = await loadImage(Buffer.from(await blob.arrayBuffer()));
    image.close = () => {};
    return image;
  });
  vi.stubGlobal('OffscreenCanvas', class {
    constructor(w,h) { this.canvas = createCanvas(w,h); }
    getContext(type) { return this.canvas.getContext(type); }
    async convertToBlob() {
      alter?.(this.canvas.getContext('2d'), this.canvas.width, this.canvas.height);
      return new Blob([this.canvas.toBuffer('image/png')],{type:'image/png'});
    }
  });
  document.createElement = tag => tag === 'canvas' ? createCanvas(1,1) : {};
  const inputs = new Map();
  const photos = Array.from({length:single ? 1 : Number(choice)}, (_,i) => {
    const {width,height,data} = pattern(scale,i+1,true);
    const canvas = createCanvas(width,height);
    canvas.getContext('2d').putImageData(new ImageData(data,width,height),0,0);
    const id = 'input-' + i;
    inputs.set(id,canvas.toBuffer('image/png'));
    return {id,widthPx:width,heightPx:height};
  });
  const job = {id:'photo-test',revision:1,photos};
  const app = compositions(id => inputs.get(id));
  await app.compose(job, { jobId:job.id, revision:job.revision, layout:single ? 'single' : mode,
    photoIds:photos.map(p=>p.id), marks:rects.map(([a,b,c,d])=>({
      kind:'mask',x1:a*scale,y1:b*scale,x2:c*scale,y2:d*scale,
    })),
  });
  const png = app.thumbnail(job,job.photos[0].id);
  return { name:'SnapperDrop-edited-01.png',size:png.byteLength,
    async arrayBuffer() { reads++; return png; } };
}

test.each([
  ['forward',1,[[128,80,144,92]]],
  ['reverse',1.25,[[112,68,128,80]]],
  ['overlap',1.5,[[128,80,144,92],[128,80,136,100]]],
  ['top',2,[[0,0,128,80]]],
  ['bottom',1,[[128,80,256,160]]],
])('가림 %s의 실제 PNG를 899초 모의 대기 뒤 처음 대조한다', async (choice,scale,marks) => {
  const file = await rendered('mask',choice,scale,marks);
  receive('1',[file],899);
  nodes.basis.value = 'sample';
  nodes.scale.value = '2';
  nodes['mask-case'].value = 'forward';
  nodes.basis.change();
  expect(nodes.guide.hidden).toBe(true);
  await vi.advanceTimersByTimeAsync(898999);
  expect(reads).toBe(0);
  await vi.advanceTimersByTimeAsync(1);
  await vi.waitFor(() => expect(nodes.results.row.className).toBe('pass'), {interval:5});
  expect(reads).toBe(1);
});

test.each(['horizontal','vertical'].flatMap(mode=>[2,3,5].map(n=>[mode,String(n)])))(
  '서로 다른 크기 패턴의 %s %s장 합치기와 흰 여백을 픽셀 단위로 대조한다', async (mode,count) => {
    const file = await rendered(mode,count,1.25);
    receive('1',[file]);
    await vi.advanceTimersByTimeAsync(1);
    await vi.waitFor(() => expect(nodes.results.row.className).toBe('pass'), {interval:5});
    expect(nodes.results.row.textContent).toContain(count+'장');
  });

test('가림 안과 밖 1픽셀씩, 여백 1픽셀의 오류와 잘못된 배율·순번을 거부한다', async () => {
  const wrong = await rendered('mask','forward',1,[[128,80,144,92]], ctx => {
    ctx.clearRect(128,80,1,1);
    ctx.clearRect(144,80,1,1);
  });
  async function rejects(file,message) {
    receive('1',[file]);
    await vi.advanceTimersByTimeAsync(1);
    await vi.waitFor(() => expect(nodes.results.row.className).toBe('fail'), {interval:5});
    expect(nodes.results.row.textContent).toContain(message);
  }
  await rejects(wrong,'가림 안 1 px · 가림 밖 1 px');
  const combined = await rendered('vertical','3',1,[],(ctx,w,h)=>ctx.clearRect(w-1,h-1,1,1));
  await rejects(combined,'흰 여백 1 px · 사진 영역 0 px');
  nodes.scale.value = '1.5';
  await rejects(combined,'배율');
  await rejects({...combined,name:'bad-02.png'},'01번 한 장');
});
