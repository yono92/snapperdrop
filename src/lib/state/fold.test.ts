import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { AutoFold } from './fold';

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); });

test('캡처 직후에만 6초 뒤 한 번 접는다', () => {
  const hide = vi.fn();
  const fold = new AutoFold(hide);
  vi.advanceTimersByTime(60000);
  expect(hide).not.toHaveBeenCalled();
  fold.captured();
  vi.advanceTimersByTime(5999);
  expect(hide).not.toHaveBeenCalled();
  vi.advanceTimersByTime(60000);
  expect(hide).toHaveBeenCalledOnce();
});

test('조작과 드래그 중 보류하고 마지막 조작이 끝나야 시간을 센다', () => {
  const hide = vi.fn();
  const fold = new AutoFold(hide);
  fold.captured();
  vi.advanceTimersByTime(5800);
  fold.pause('pointer', true);
  fold.pause('busy', true);
  fold.pause('pointer', false);
  vi.advanceTimersByTime(7000);
  expect(hide).not.toHaveBeenCalled();
  fold.pause('busy', false);
  vi.advanceTimersByTime(5900);
  fold.pause('keyboard', true);
  vi.advanceTimersByTime(7000);
  expect(hide).not.toHaveBeenCalled();
  fold.pause('keyboard', false);
  vi.advanceTimersByTime(6000);
  expect(hide).toHaveBeenCalledOnce();
});

test('최근 작업을 다시 열거나 드래그를 취소하면 자동 접기를 해제한다', () => {
  const hide = vi.fn();
  const fold = new AutoFold(hide);
  fold.pause('busy', true);
  fold.captured();
  fold.cancel();
  fold.pause('busy', false);
  vi.advanceTimersByTime(6000);
  fold.captured();
  vi.advanceTimersByTime(5999);
  fold.captured();
  vi.advanceTimersByTime(5999);
  expect(hide).not.toHaveBeenCalled();
  fold.cancel();
  vi.advanceTimersByTime(50000);
  expect(hide).not.toHaveBeenCalled();
});
