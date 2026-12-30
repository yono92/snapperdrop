import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import {
  capture, copyPhoto, removePhoto, forgetJob, showRecent, finishRegion, message, type Job,
} from './index';

beforeEach(() => vi.stubGlobal('window', { crypto: globalThis.crypto }));
afterEach(() => { clearMocks(); vi.unstubAllGlobals(); });

test('촬영, 편집, 복사 요청은 허용 필드만 보낸다', async () => {
  const calls: unknown[] = [];
  mockIPC((cmd, args) => { calls.push([cmd, args]); });
  const job: Job = { id: 'j9', revision: 2, expiresAt: 12345,
    photos: [{ id: 'p8', widthPx: 123, heightPx: 99 }] };
  const ref = { jobId: 'j9', revision: 2 };
  const target = { ...ref, photoId: 'p8' };
  await capture();
  await capture(job);
  await copyPhoto(job, 'p8');
  await removePhoto(job, 'p8');
  await forgetJob(job);
  await showRecent('j9');
  await showRecent();
  const rect = { x1: 12, x2: 32, y1: 18, y2: 40 };
  await finishRegion(3, rect);
  await finishRegion(5, null);
  expect(calls).toEqual([
    ['begin_capture', { mode: 'new' }], ['begin_capture', { mode: 'append', ...ref }],
    ['copy_photo', target], ['remove_photo', target], ['forget_job', ref],
    ['show_recent', { jobId: 'j9' }], ['show_recent', {}],
    ['submit_region', { requestId: 3, rect }], ['cancel_region', { requestId: 5 }],
  ]);
});

test('권한 거부, 영역 미지원, 화면 변경을 구분하고 내부 오류를 노출하지 않는다', () => {
  const texts = ['PERMISSION_DENIED','AREA_UNAVAILABLE','DISPLAY_CHANGED']
    .map(code => message({code}));
  expect(new Set(texts).size).toBe(3);
  for (const code of ['constructor', '__proto__', '/tmp/user.png']) {
    expect(message({code})).toBe(message(undefined));
  }
});
