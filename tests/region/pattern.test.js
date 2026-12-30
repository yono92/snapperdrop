import { test, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import './pattern.js';

const { pattern, compare, header } = globalThis.SnapperPattern;

test.each([
  [1, 256, 160], [1.25, 320, 200], [1.5, 384, 240], [2, 512, 320],
])('화면 배율 %s에서 한 픽셀 크기 및 가장자리 혼입을 찾는다', (scale, width, height) => {
  const sample = pattern(scale);
  expect([sample.width, sample.height]).toEqual([width, height]);
  const file = structuredClone(sample);
  expect(compare(sample, file).matches).toBe(true);
  expect(compare(sample, { ...file, height: height - 1 })).toEqual({ matches: false, kind: 'dimensions' });
  const pixel = (x, y, channel) => (y * width + x) * 4 + channel;
  file.data[pixel(width - 1, 0, 0)]++;
  file.data[pixel(0, height - 1, 1)]++;
  file.data[pixel(41, 42, 2)]++;
  file.data[pixel(9, 10, 3)]--;
  expect(compare(sample, file)).toEqual({ matches: false, kind: 'pixels', errors: 4, edge: 2 });
});

test('시험 배율이나 PNG 형식이 맞지 않으면 거부한다', () => {
  expect(pattern(0)).toBeNull();
  expect(pattern(1.35)).toBeNull();
  for (const n of [0, 23, 24, 80]) expect(header(new ArrayBuffer(n))).toBeNull();
  const sample = readFileSync(new URL('../fixtures/SnapperDrop-test-01.png', import.meta.url));
  const bytes = Uint8Array.from(sample.subarray(0, 24));
  expect(header(bytes.buffer)).toEqual({ width: 1080, height: 720 });
  bytes[13] = 0;
  expect(header(bytes.buffer)).toBeNull();
});

test('묶음의 다섯 가지 패턴을 구분하고 허용 범위 밖 순번을 거부한다', () => {
  for (let i = 1; i <= 5; i++) {
    const sample = pattern(1.25, i);
    for (let j = 1; j <= 5; j++) {
      expect(compare(sample, pattern(1.25, j)).matches).toBe(i === j);
    }
  }
  for (const number of [0, 6, 1.2, NaN]) expect(pattern(1, number)).toBeNull();
});
