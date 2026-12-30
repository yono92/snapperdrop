'use strict';

const { pattern, pixels, header } = globalThis.SnapperPattern;
const number = document.querySelector('#number');
const varied = document.querySelector('#varied');
const target = document.querySelector('#pattern');
const file = document.querySelector('#file');
const statusLine = document.querySelector('#status');
const count = document.querySelector('#count');
const results = document.querySelector('#results');
let generation = 0;
let scale;
let current;
let reference;
let total = 0;
let passed = 0;

function resize() {
  const size = varied.checked ? number.value : '1';
  if (scale === devicePixelRatio && current === number.value && target.dataset.size === size) return;
  scale = devicePixelRatio;
  current = number.value;
  target.dataset.size = size;
  reference = pattern(scale, Number(current), varied.checked);
  target.hidden = !reference;
  file.disabled = !reference;
  if (reference) {
    target.width = reference.width;
    target.height = reference.height;
    target.getContext('2d').putImageData(new ImageData(reference.data, target.width, target.height), 0, 0);
  } else {
    target.getContext('2d').clearRect(0, 0, target.width, target.height);
  }
  document.querySelector('#size').textContent = reference
    ? Math.round(scale * 100) + '% · ' + reference.width + ' × ' + reference.height + ' px'
    : '지원하는 시험 배율은 100%, 125%, 150%, 200%입니다.';
}
window.addEventListener('resize', resize);
window.addEventListener('focus', resize);
number.addEventListener('change', resize);
varied.addEventListener('change', resize);
resize();

async function inspect(png, ref) {
  if (!png || png.size > 8 * 1024 * 1024) return '작은 패턴만 찍어 PNG 한 장으로 전달해 주세요.';
  const dimensions = header(await png.slice(0, 24).arrayBuffer());
  if (!dimensions) return 'PNG를 확인할 수 없습니다.';
  if (dimensions.width !== ref.width || dimensions.height !== ref.height) {
    return '크기 불일치 · 받은 사진 ' + dimensions.width + ' × ' + dimensions.height + ' px';
  }
  const result = await pixels(png, ref);
  if (result.kind === 'dimensions') return '이미지 크기 정보가 일치하지 않습니다.';
  if (!result.matches) return '불일치 ' + result.errors + ' px · 그중 테두리 ' + result.edge + ' px';
  return null;
}

file.addEventListener('change', async () => {
  resize();
  if (!file.files.length || !reference) return;
  const selected = file.files[0];
  const tag = generation;
  const label = '#' + ++total + ' · ' + current + '번 · ' + Math.round(scale * 100) + '% · ';
  const row = document.createElement('li');
  results.prepend(row);
  file.value = '';
  row.textContent = label + '비교 중';
  const error = await inspect(selected, reference).catch(() => '사진을 읽을 수 없습니다.');
  if (generation !== tag) return;
  if (!error) passed++;
  row.className = error ? 'fail' : 'pass';
  row.textContent = label + (error ?? '크기와 모든 픽셀 일치');
  count.textContent = total + '회 중 ' + passed + '회 일치';
  statusLine.textContent = row.textContent;
});
document.querySelector('#clear').addEventListener('click', () => {
  generation++;
  passed = total = 0;
  results.replaceChildren();
  count.textContent = '0회';
  statusLine.textContent = '';
});
