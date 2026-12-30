import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { CardSession, type ViewState } from './session';
import type { Job, Snapshot } from '../ipc';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((ok, no) => { resolve = ok; reject = no; });
  return { promise, resolve, reject };
}

function snapshot(seq: number, id: string): Snapshot {
  const job: Job = {
    id, revision: 1, expiresAt: 600000, photos: [{ id: 'photo-' + id, widthPx: 45, heightPx: 90 }],
  };
  return { seq, activeJobId: id, busy: false, jobs: [job] };
}

let session: CardSession;
let view: ViewState;
let count: number;
let next: Snapshot;
let released: string[];
const image = new ArrayBuffer(4);

beforeEach(() => {
  count = 0;
  released = [];
  next = snapshot(1, 'old');
  vi.stubGlobal('window', { crypto: globalThis.crypto });
  vi.spyOn(URL, 'createObjectURL').mockImplementation(() => 'blob:photo-' + (++count));
  vi.spyOn(URL, 'revokeObjectURL').mockImplementation(url => { released.push(url); });
  session = new CardSession(state => { view = state; });
});
afterEach(() => {
  session.dispose();
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

test('빠른 전환 중 오래 걸린 사진이 새 카드로 되돌아오지 않는다', async () => {
  const late = deferred<ArrayBuffer>();
  mockIPC((cmd, payload) => {
    if (cmd === 'get_snapshot') return next;
    if (cmd === 'read_thumbnail') {
      return (payload as { jobId: string }).jobId === 'old' ? late.promise : image;
    }
  }, { shouldMockEvents: true });
  const pending = session.refresh();
  await Promise.resolve();
  next = snapshot(2, 'new');
  await session.refresh();
  expect(view.job?.id).toBe('new');
  late.resolve(image);
  await pending;
  expect(view.job?.id).toBe('new');
  expect(view.urls).toEqual(['blob:photo-1']);
  await session.refresh();
  expect(count).toBe(1);
  next = { seq: 3, activeJobId: null, jobs: [], busy: false };
  await session.refresh();
  expect(released).toEqual(['blob:photo-1']);
  expect(view.job).toBeUndefined();
  expect(view.urls).toEqual([]);
});

test('재연결, 추가 촬영, 취소, 목록 열기와 창 해제 시 미리보기 수명을 지킨다', async () => {
  mockIPC(cmd => cmd === 'get_snapshot' ? next : image, { shouldMockEvents: true });
  await session.connect();
  await session.connect();
  expect(count).toBe(1);
  next = snapshot(3, 'new');
  await emit('capture-finished', {requestId: 2, seq: 3, outcome: 'captured'});
  await vi.waitFor(() => expect(view.job?.id).toBe('new'));
  expect(released).toEqual(['blob:photo-1']);
  await emit('capture-finished', {requestId: 4, seq: 5, outcome: 'cancelled'});
  expect(view.notice).toContain('취소');
  expect(view.job?.id).toBe('new');
  session.menu(true);
  expect(view.menu).toBe(true);
  await emit('recent-opened');
  expect(view.menu).toBe(false);
  session.dispose();
  expect(released).toEqual(['blob:photo-1', 'blob:photo-2']);
});

test('삭제 중 이중 클릭을 막고 실패하면 원래 사진을 유지한다', async () => {
  let n = 0;
  const removed = deferred<void>();
  mockIPC(cmd => {
    if (cmd === 'get_snapshot') return next;
    if (cmd === 'remove_photo') { n++; return removed.promise; }
    return image;
  }, { shouldMockEvents: true });
  await session.connect();
  const job = view.job!;
  const first = session.remove(job, job.photos[0].id);
  await session.remove(job, job.photos[0].id);
  expect(n).toBe(1);
  removed.reject({code:'STORAGE_FAILED'});
  await first;
  expect(view.job?.id).toBe('old');
  expect(view.busy).toBe(false);
  expect(view.notice).toContain('저장 공간');
  expect(released).toEqual([]);
});

test('새 촬영 뒤에만 접으며 드래그 취소가 응답보다 빨라도 즉시 다시 시도한다', async () => {
  vi.useFakeTimers();
  let hidden = 0;
  let calls = 0;
  mockIPC(async cmd => {
    if (cmd === 'get_snapshot') return next;
    if (cmd === 'hide_card') { hidden++; return; }
    if (cmd === 'start_drag') {
      calls++;
      const id = next.seq + 1;
      next = { ...next, seq: id + 1 };
      await emit('drag-finished', {attemptId:id, seq:next.seq, outcome:'cancelled'});
      return { attemptId:id };
    }
    return image;
  }, { shouldMockEvents:true });
  await session.connect();
  next = snapshot(3, 'new');
  await emit('capture-finished', {requestId:2, seq:3, outcome:'captured'});
  await vi.advanceTimersByTimeAsync(5999);
  expect(hidden).toBe(0);
  await vi.advanceTimersByTimeAsync(1);
  expect(hidden).toBe(1);
  await emit('recent-opened');
  await vi.advanceTimersByTimeAsync(100);
  const selection = { jobId:'new', revision:1, photoIds:['photo-new'], kind:'single' } as const;
  for (let i = 0; i < 2; i++) {
    await session.send({ ...selection, photoIds: [...selection.photoIds] });
    await vi.advanceTimersByTimeAsync(50);
    expect(view.busy).toBe(false);
    expect(view.notice).toContain('취소');
  }
  expect(calls).toBe(2);
  await vi.advanceTimersByTimeAsync(60000);
  expect(hidden).toBe(1);
});

test('첫 시도의 늦은 접수 오류가 진행 중인 재시도를 풀지 않는다', async () => {
  let count = 0;
  const first = deferred<{ attemptId: number }>();
  mockIPC(cmd => {
    if (cmd === 'get_snapshot') return next;
    if (cmd === 'start_drag') return ++count === 1 ? first.promise : { attemptId: 4 };
    return image;
  }, { shouldMockEvents: true });
  await session.connect();
  const selection = { jobId: 'old', revision: 1, photoIds: ['photo-old'], kind: 'single' as const };
  const earlier = session.send(selection);
  next = snapshot(3, 'old');
  await emit('drag-finished', { attemptId: 2, seq: 3, outcome: 'failed' });
  await session.send(selection);
  expect(view.busy).toBe(true);
  first.reject({ code: 'FILE_UNAVAILABLE' });
  await earlier;
  expect(view.busy).toBe(true);
  expect(view.notice).toBe('');
  await session.send(selection);
  expect(count).toBe(2);
  next = snapshot(5, 'old');
  await emit('drag-finished', { attemptId: 4, seq: 5, outcome: 'cancelled' });
  expect(view.busy).toBe(false);
  expect(view.notice).toContain('취소');
});
