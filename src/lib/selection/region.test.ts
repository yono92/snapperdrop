import { expect, test } from 'vitest';
import { aligned, pixelLength, selectionId, selectionSpace, rectangle } from './region';

test('로컬 선택 창 형식만 요청과 연결한다', () => {
  expect(selectionId('selection-42-0')).toBe(42);
  for (const name of ['card', 'selection-0-1','selection-1', 'selection-1-3-2', 'selection-02-1', 'selection-1-NaN']) {
    expect(selectionId(name)).toBeNull();
  }
});

test('선택한 모니터 안에서만 역방향과 소수점 좌표를 유지한다', () => {
  expect(rectangle([15.5, 20], [-30, 200], [120, 50]))
    .toEqual({ x1: 15.5, y1: 20, x2: 0, y2: 50 });
  expect(rectangle([0, 0], [2, 0], [100, 100])).toBeNull();
  expect(rectangle([99, 99], [99, 99], [100, 100])).toBeNull();
  expect(rectangle([NaN, 10], [5, 5], [100, 100])).toBeNull();
});

test('Windows 물리 좌표는 그대로 두고 Retina는 표시한 테두리와 촬영 단위를 맞춘다', () => {
  expect(aligned([12.5, 12.75], 1.5)).toEqual([12.5, 12.75]);
  expect(aligned([12.5, 12.75], 2, [3840, 2160, 1920, 1080])).toEqual([13, 13]);
  expect(pixelLength(3.5, 20.25, 1.5)).toBe(26);
});

test('나누어떨어지지 않는 X11 배율에서도 인접한 911개 영역이 전 픽셀을 한 번씩 덮는다', () => {
  const grid = [1366, 768, 911, 512] as const;
  const edge = (i: number) => aligned([i * 1366 / 911 / 1.5, 10], 1.5, grid)[0];
  let total = 0;
  for (let i = 0; i < 911; i++) {
    const length = pixelLength(edge(i), edge(i + 1), 1.5);
    expect([1, 2]).toContain(length);
    total += length;
  }
  expect(total).toBe(1366);
});

test('창 크기가 올림 또는 내림돼도 실제 화면의 오른쪽과 아래쪽을 넘거나 누락하지 않는다', () => {
  for (const scale of [1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 3]) {
    for (const width of [1365, 1366, 1919, 2560, 3840]) {
      const height = 769;
      const space = selectionSpace(scale, [Math.round(width / scale), Math.round(height / scale)],
        { grid: [width, height, width, height], scale });
      const rect = rectangle([4096, 4096], [-1, -1], space.viewport)!;
      expect(pixelLength(rect.x1, rect.x2, space.ratio)).toBe(width);
      expect(pixelLength(rect.y1, rect.y2, space.ratio)).toBe(height);
      expect(space.logical(rect)).toEqual(rect);
    }
  }
});

test('웹뷰 확대 배율과 모니터 배율이 달라도 같은 물리 경계를 논리 좌표로 전달한다', () => {
  const display = { grid: [1366, 768, 1366, 768] as const, scale: 1.5 };
  const space = selectionSpace(1.875, [729, 410], display);
  const rect = { x1: 4, y1: 8, x2: space.viewport[0], y2: space.viewport[1] };
  expect(space.logical(rect)).toEqual({x1: 5, y1: 10, x2: 1366 / 1.5, y2: 512});
  expect(space.logical(null)).toBeNull();
  expect(selectionSpace(1.5000001, [911, 512], display).ratio).toBe(1.5);
});
