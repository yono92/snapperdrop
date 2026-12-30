import { expect, test, vi } from 'vitest';
import { harness, status } from './test-support';

test('자동 확인은 기본 해제 상태이며 설정 반영이나 자동 확인이 창을 열지 않는다', async () => {
  const h = harness(status('idle'));
  await h.session.connect();
  expect(h.api.enable).not.toHaveBeenCalled();
  await h.session.enable(true);
  expect(h.view().status?.enabled).toBe(true);
  h.event({...status('available',3), enabled:true});
  await vi.waitFor(() => expect(h.view().status?.seq).toBe(3));
  h.api.enable.mockResolvedValue(status('available',4));
  await h.session.enable(false);
  expect(h.view().status?.enabled).toBe(false);
  expect(h.show).not.toHaveBeenCalled();
  expect(h.api.check).not.toHaveBeenCalled();
  expect(h.api.download).not.toHaveBeenCalled();
  expect(h.api.install).not.toHaveBeenCalled();
});

test('설정 저장 실패를 알리고 직접 확인은 계속 제공한다', async () => {
  const h = harness(status('idle'));
  await h.session.connect();
  h.api.enable.mockRejectedValue({ code:'STORAGE_FAILED' });
  await h.session.enable(true);
  expect(h.view().status?.enabled).toBe(false);
  expect(h.view().issue).toContain('저장');
  await h.session.check();
  expect(h.api.check).toHaveBeenCalledOnce();
});
