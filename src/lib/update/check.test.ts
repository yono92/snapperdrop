import { expect, test, vi } from 'vitest';
import { harness, status } from './test-support';

test('확인 중 중복 입력을 합치고 오프라인 실패 이후 수동 재시도를 받는다', async () => {
  const h = harness(status('idle'));
  await h.session.connect();
  expect(h.api.check).not.toHaveBeenCalled();
  await Promise.all([h.session.check(), h.session.check()]);
  await h.session.check();
  expect(h.api.check).toHaveBeenCalledTimes(1);
  h.event({ ...status('failed', 3), error:'NETWORK' });
  await vi.waitFor(() => expect(h.view().status?.error).toBe('NETWORK'));
  h.api.check.mockResolvedValue(status('available', 4));
  await h.session.check();
  expect(h.view().status?.nextVersion).toBe('0.1.10');
  expect(h.api.download).not.toHaveBeenCalled();
  expect(await h.session.defer()).toBe(true);
  expect(h.api.cancel).not.toHaveBeenCalled();
  h.tray();
  expect(h.show).toHaveBeenCalledTimes(1);
  expect(h.api.check).toHaveBeenCalledTimes(2);
  h.session.dispose();
  expect(h.stop).toHaveBeenCalledTimes(2);
});

test('트레이 갱신보다 늦은 조회는 무시하며 자동 이벤트는 창을 열지 않는다', async () => {
  const h = harness(status('idle'));
  await h.session.connect();
  let resolve!: (s: ReturnType<typeof status>) => void;
  h.api.status.mockImplementationOnce(() => new Promise(done => { resolve = done; }));
  const older = h.session.refresh();
  h.event(status('available', 7));
  await vi.waitFor(() => expect(h.view().status?.seq).toBe(7));
  resolve(status('current', 6));
  await older;
  h.event(status('failed', 3));
  expect(h.view().status?.phase).toBe('available');
  expect(h.show).not.toHaveBeenCalled();
  h.session.dispose();
  h.tray();
  expect(h.show).not.toHaveBeenCalled();
});
