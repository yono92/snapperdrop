import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { startDrag, readThumbnail, getSnapshot, hideCard, type Job } from '../ipc';
import { gesture, select } from './selection';

const job: Job = {
  id: 'j1', revision: 3, expiresAt: 600000, photos: ['a', 'b', 'c'].map(id => ({ id, widthPx: 1200, heightPx: 800 })),
};

beforeEach(() => vi.stubGlobal('window', { crypto: globalThis.crypto }));
afterEach(() => { clearMocks(); vi.unstubAllGlobals(); });

test('일반 클릭, 버튼, 보조 버튼과 다른 포인터는 전송하지 않는다', () => {
  const g = gesture();
  const down = { pointerId: 1, clientX: 0, clientY: 0, button: 0, isPrimary: true };
  expect(g.press(down, false)).toBe(false);
  expect(g.press({ ...down, button: 2 }, true)).toBe(false);
  expect(g.move({ ...down, clientX: 9, buttons: 1 })).toBe(false);
  expect(g.press(down, true)).toBe(true);
  expect(g.move({ ...down, clientY: 3, buttons: 1 })).toBe(false);
  expect(g.move({ ...down, pointerId: 2, clientX: 15, buttons: 1 })).toBe(false);
  g.clear();
  expect(g.move({ ...down, clientX: 20, buttons: 1 })).toBe(false);
});

test('한 번 끌 때 한 번만 선택한 사진 ID를 전송한다', async () => {
  const g = gesture();
  const invoke = vi.fn(() => ({ attemptId: 2 }));
  mockIPC(invoke);
  g.press({ pointerId: 1, clientX: 0, clientY: 0, button: 0, isPrimary: true }, true);
  for (const clientX of [0, 2, 7, 9, 10]) {
    if (g.move({ pointerId: 1, clientX, clientY: 0, buttons: 1 })) {
      await startDrag(select(job, 'b'));
    }
  }
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(invoke.mock.calls[0]).toMatchObject(['start_drag', {
    kind: 'single', photoIds: ['b'], jobId: 'j1', revision: 3,
  }]);
});

test('손잡이는 두 장 이상일 때 촬영 순서를 그대로 보낸다', async () => {
  const calls: unknown[] = [];
  mockIPC((cmd, args) => { calls.push([cmd, args]); return { attemptId: 1 }; });
  await startDrag(select(job));
  expect(calls).toEqual([['start_drag', {
    kind: 'bundle', jobId: 'j1', revision: 3, photoIds: ['a', 'b', 'c'],
  }]]);
  expect(() => select({ ...job, photos: job.photos.slice(0, 1) })).toThrow();
  expect(() => select(job, 'other')).toThrow();
});

test('카드 조회와 접기에는 파일 경로가 없다', async () => {
  const calls: unknown[] = [];
  mockIPC((cmd, args) => { calls.push([cmd, args]); });
  await getSnapshot();
  await readThumbnail('j1', 'b');
  await hideCard();
  expect(calls).toEqual([
    ['get_snapshot', {}], ['read_thumbnail', { jobId: 'j1', photoId: 'b' }], ['hide_card', {}],
  ]);
});
