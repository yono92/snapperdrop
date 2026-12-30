import { describe, test, expect } from 'vitest';
import { DragState } from './drag';

describe('전달 시도', () => {
  test.each(['cancelled', 'failed', 'dropped'] as const)('%s 이후 재시도한다', outcome => {
    const s = new DragState();
    expect(s.begin()).toBe(true);
    expect(s.begin()).toBe(false);
    s.accept(2);
    expect(s.finish({ attemptId: 2, seq: 3, outcome })).toBe(true);
    expect(s.busy).toBe(false);
    expect(s.begin()).toBe(true);
    expect(s.finish({ attemptId: 2, seq: 3, outcome })).toBe(false);
    expect(s.busy).toBe(true);
  });

  test('종료 이벤트가 접수 응답보다 먼저 와도 되돌리지 않는다', () => {
    const s = new DragState();
    s.begin();
    s.finish({ attemptId: 2, seq: 3, outcome: 'cancelled' });
    s.accept(2);
    expect(s.busy).toBe(false);
    s.begin();
    s.accept(4);
    expect(s.finish({ attemptId: 2, seq: 3, outcome: 'failed' })).toBe(false);
    expect(s.busy).toBe(true);
    s.reject();
    expect(s.busy).toBe(false);
  });

  test('기존 작업의 늦은 이벤트와 오래된 조회 결과를 무시한다', () => {
    const s = new DragState();
    expect(s.sync(8, false)).toBe(true);
    expect(s.sync(7, true)).toBe(false);
    s.begin();
    expect(s.finish({ attemptId: 3, seq: 4, outcome: 'cancelled' })).toBe(false);
    s.accept(9);
    expect(s.sync(8, false)).toBe(false);
    expect(s.busy).toBe(true);
    s.sync(10, false);
    expect(s.busy).toBe(false);
  });

  test('조회 뒤에 도착한 취소는 한 번만 알리고 다른 시도로 넘기지 않는다', () => {
    const s = new DragState();
    s.sync(1, false);
    s.begin();
    s.accept(2);
    s.sync(3, false);
    const cancelled = { attemptId: 2, seq: 3, outcome: 'cancelled' } as const;
    expect(s.finish(cancelled)).toBe(true);
    expect(s.finish(cancelled)).toBe(false);
    s.begin();
    s.accept(4);
    s.sync(5, false);
    expect(s.begin()).toBe(true);
    expect(s.finish({ attemptId: 4, seq: 5, outcome: 'failed' })).toBe(false);
    expect(s.busy).toBe(true);
  });
});
