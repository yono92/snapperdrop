'use strict';

// 고정된 합성 시료의 크기와 SHA-256. 원본을 미리 읽지 않아 지연 시험에 영향을 주지 않는다.
const samples = [
  {
    "width": 1080,
    "height": 720,
    "hash": "853c6aed6ea282cf7fc9f0d529db854f537528d366809e555407ade3934c29c1"
  },
  {
    "width": 1140,
    "height": 760,
    "hash": "f746fa35dd8b3d664b1184d93d086463861822b91cd601450d736d6b085c991b"
  },
  {
    "width": 1200,
    "height": 800,
    "hash": "2cf83df32d21d4d72d9a08c4b3c69b1ab6fa62cc46f32a14d51dd05997210e72"
  },
  {
    "width": 1260,
    "height": 840,
    "hash": "fd932b38cf58a1187a288a1aa953de256e413b24b5592767e7e91d5641013ac8"
  },
  {
    "width": 1320,
    "height": 880,
    "hash": "84d8c8dded7ad309451bcb894a755509f668946dc7a07d43c9a29e11fae80c43"
  }
];
const input = document.querySelector('#files');
const results = document.querySelector('#results');
const statusLine = document.querySelector('#status');
const count = document.querySelector('#count');
const timers = new Set();
let number = 0;
let passed = 0;
let generation = 0;

const basisField = document.querySelector('#basis');
const expectedField = document.querySelector('#expected');
const maskField = document.querySelector('#mask-case');
const countField = document.querySelector('#pieces');
const scaleField = document.querySelector('#scale');
const joined = mode => mode === 'horizontal' || mode === 'vertical';
function selection() {
  const mode = basisField.value;
  return mode === 'mask' ? maskField : joined(mode) ? countField : expectedField;
}
function showOptions() {
  const active = selection();
  for (const select of [expectedField,maskField,countField]) select.parentElement.hidden = select !== active;
  const text = globalThis.SnapperReference.instructions(basisField.value, active.value);
  document.querySelector('#guide').hidden = !text;
  document.querySelector('#instructions').textContent = text;
}
for (const field of [basisField, maskField, countField]) field.addEventListener('change', showOptions);
showOptions();

async function inspect(file, basis, expected, scale) {
  const edited = expected === 'edited';
  const suffix = /-0([1-5])\.png$/.exec(file.name);
  if (!suffix) throw new Error('파일명에서 순번을 찾을 수 없습니다.');
  const slot = Number(suffix[1]);
  if (edited && slot > 2) throw new Error('사진을 뺀 뒤 순번이 이어지지 않습니다.');
  const number = edited && slot === 2 ? 3 : slot;
  if (file.size > 8 * 1024 * 1024) throw new Error('시험용 사진 크기를 초과했습니다.');
  const bytes = await file.arrayBuffer();
  if (basis === 'mask' || joined(basis)) {
    if (slot !== 1) throw new Error('편집 결과는 01번 한 장이어야 합니다.');
    const { header, pixels } = globalThis.SnapperPattern;
    const ref = globalThis.SnapperReference.reference(basis, expected, scale);
    const bounds = header(bytes);
    if (!ref || bounds?.width !== ref.width || bounds.height !== ref.height) {
      throw new Error('편집 결과의 크기 또는 배율이 다릅니다.');
    }
    const result = await pixels(new Blob([bytes], { type: 'image/png' }), ref);
    if (result.kind !== 'pixels') throw new Error('PNG를 정상적으로 읽을 수 없습니다.');
    if (!result.matches) {
      const [inside, outside] = basis === 'mask' ? ['가림 안', '가림 밖'] : ['흰 여백', '사진 영역'];
      throw new Error(inside + ' ' + result.zoneErrors + ' px · ' + outside + ' ' +
        (result.errors - result.zoneErrors) + ' px 불일치');
    }
    return { id:1, label:ref.label + ' · ' + ref.width + ' × ' + ref.height + ' px · 모든 픽셀 일치' };
  }
  if (basis === 'pattern' || basis === 'varied') {
    const { header, pattern, pixels } = globalThis.SnapperPattern;
    const limits = header(bytes);
    const varied = basis === 'varied';
    const ref = limits && pattern(varied ? scale : limits.width / 256, number, varied);
    if (!ref || limits.width !== ref.width || limits.height !== ref.height) throw new Error('패턴 크기가 다릅니다.');
    const result = await pixels(new Blob([bytes], { type: 'image/png' }), ref);
    if (!result.matches) throw new Error('파일 순번과 영역 패턴의 픽셀이 일치하지 않습니다.');
    return { id: number, label: number + '번 패턴 · ' + ref.width + ' × ' + ref.height + ' px' };
  }
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  const hex = Array.from(new Uint8Array(digest), value => value.toString(16).padStart(2,'0')).join('');
  const idx = samples.findIndex(sample => sample.hash === hex);
  if (idx < 0) throw new Error('테스트 원본과 다른 파일이 있습니다.');
  const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
  const {width, height} = bitmap;
  bitmap.close();
  if (width !== samples[idx].width || height !== samples[idx].height) throw new Error('픽셀 크기가 다릅니다.');
  if (idx + 1 !== number) throw new Error('파일명 순번과 사진이 다릅니다.');
  return {id: idx + 1, label: (idx + 1) + '번 · ' + width + ' × ' + height + ' px'};
}

input.addEventListener('change', () => {
  const files = Array.from(input.files);
  input.value = '';
  if (!files.length) return;
  const expected = selection().value;
  const basis = basisField.value;
  const scale = Number(scaleField.value);
  const delay = Number(document.querySelector('#delay').value);
  const ids = basis === 'mask' || joined(basis) ? [1] : expected === 'edited' ? [1, 3] : expected.startsWith('all')
    ? Array.from({length:Number(expected.slice(3))}, (_,i) => i+1) : [Number(expected)];
  const id = ++number;
  const current = generation;
  const start = performance.now();
  const row = document.createElement('li');
  const prefix = '#' + id + ' · ' + new Date().toLocaleTimeString('ko-KR') + ' · ' + files.length + '장';
  results.prepend(row);
  count.textContent = number + '회';
  statusLine.textContent = '파일을 받았습니다. 창을 닫지 마세요.';
  row.textContent = prefix + ' · ' + delay + '초 뒤 처음 읽습니다.';
  const timer = setTimeout(async () => {
    timers.delete(timer);
    const elapsedMs = performance.now() - start;
    const elapsed = (elapsedMs / 1000).toFixed(3);
    // 절전·백그라운드 제한으로 유예 경계를 놓친 회차는 성공이나 파일 손실로 판정하지 않는다.
    if (delay === 899 && (elapsedMs < 899000 || elapsedMs >= 900000)) {
      row.className = 'retry';
      row.textContent = prefix + ' · 재시험 · ' + elapsed + '초에 깨어나 899초 첫 읽기를 생략했습니다.';
      statusLine.textContent = number + '회 중 ' + passed + '회 일치 · 대기 중 ' + timers.size + '회';
      return;
    }
    try {
      if (files.length !== ids.length) throw new Error('기대한 장수와 다릅니다.');
      if (new Set(files.map(file => file.name.slice(0, -7))).size > 1) {
        throw new Error('서로 다른 묶음의 파일입니다.');
      }
      const received = await Promise.all(files.map(file => inspect(file, basis, expected, scale)));
      if (current !== generation) return;
      received.sort((a,b) => a.id - b.id);
      if (received.some((item,i) => item.id !== ids[i])) throw new Error('다른 사진이거나 중복된 사진입니다.');
      row.className = 'pass';
      row.textContent = prefix + ' · 일치 · 첫 읽기 ' + elapsed + '초\n' + received.map(p => p.label).join('  /  ');
      passed++;
    } catch (e) {
      if (current !== generation) return;
      const detail = e.constructor === Error ? e.message : '파일을 읽을 수 없습니다.';
      row.className = 'fail';
      row.textContent = prefix + ' · 실패 · 첫 읽기 ' + elapsed + '초\n' + detail;
    }
    statusLine.textContent = number + '회 중 ' + passed + '회 일치 · 대기 중 ' + timers.size + '회';
  }, delay * 1000);
  timers.add(timer);
});

input.addEventListener('dragenter', () => input.parentElement.classList.add('hover'));
for (const type of ['dragleave','drop']) {
  input.addEventListener(type, () => input.parentElement.classList.remove('hover'));
}
document.querySelector('#clear').addEventListener('click', () => {
  generation++;
  for (const timer of timers) clearTimeout(timer);
  timers.clear();
  results.replaceChildren();
  number = passed = 0;
  count.textContent = '0회';
  statusLine.textContent = '아직 받은 파일이 없습니다.';
});
