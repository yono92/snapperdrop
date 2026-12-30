import { expect, test, vi } from 'vitest';
import { harness, status } from './test-support';
import { restartWarning, progressText } from './session';

test('진행률 표시, 취소와 연기로 설치를 시작하지 않는다', async () => {
  const h = harness(status('available'));
  await h.session.connect();
  await h.session.download();
  expect(h.api.download).toHaveBeenCalledWith('u7');
  const partial = { ...status('downloading', 3), receivedBytes:512000, totalBytes:1024000 };
  h.event(partial);
  await vi.waitFor(() => expect(h.view().status?.seq).toBe(3));
  expect(progressText(partial)).toContain('50%');
  expect(progressText({...partial, totalBytes:null})).not.toContain('%');
  await h.session.cancel();
  expect(h.api.cancel).toHaveBeenCalledWith('u7');
  expect(h.view().status?.attemptId).toBe('u9');
  h.event(status('ready', 5));
  await vi.waitFor(() => expect(h.view().status?.phase).toBe('ready'));
  h.api.cancel.mockResolvedValue({ ...status('available', 6), attemptId:'u11' });
  expect(await h.session.defer()).toBe(true);
  expect(h.api.cancel).toHaveBeenCalledTimes(2);
  expect(h.api.install).not.toHaveBeenCalled();
});

test('닫기, 작업 중 보류, 다른 후보로 변경한 뒤에 이전 승인은 무효다', async () => {
  const h = harness(status('ready'));
  await h.session.connect();
  expect(restartWarning).toContain('최근 캡처 목록이 비워집니다');
  await h.session.approve(false);
  h.session.ask();
  h.session.dismiss();
  await h.session.approve(false);
  h.session.ask();
  await h.session.approve(true);
  expect(h.view().confirm).toBeNull();
  h.session.ask();
  h.event({ ...status('ready', 3), attemptId:'u11' });
  await vi.waitFor(() => expect(h.view().status?.seq).toBe(3));
  await h.session.approve(false);
  expect(h.api.install).not.toHaveBeenCalled();
  h.session.ask();
  await Promise.all(Array.from({length:5}, () => h.session.approve(false)));
  expect(h.api.install).toHaveBeenCalledOnce();
  expect(h.api.install).toHaveBeenCalledWith('u11');
  h.event({ ...status('ready', 7), error:'BUSY', attemptId:'u12' });
  await vi.waitFor(() => expect(h.view().status?.seq).toBe(7));
  await h.session.approve(false);
  expect(h.api.install).toHaveBeenCalledOnce();
});

test('검토 중 시작된 작업이 끝나도 이전 승인을 복원하지 않는다', async () => {
  const h = harness(status('ready'));
  await h.session.connect();
  h.session.ask();
  expect(h.view().confirm).toBe('u7');
  h.session.interruptApproval();
  await h.session.approve(false);
  expect(h.view().confirm).toBeNull();
  expect(h.api.install).not.toHaveBeenCalled();
  h.session.ask();
  await h.session.approve(false);
  expect(h.api.install).toHaveBeenCalledOnce();
});

test('먼저 시작한 호출의 늦은 오류가 새 성공 상태를 덮어쓰지 않는다', async () => {
  const h = harness(status('idle'));
  await h.session.connect();
  let fail!: (value: unknown) => void;
  h.api.check.mockImplementationOnce(() => new Promise((_, reject) => { fail = reject; }));
  const check = h.session.check();
  h.event(status('current', 7));
  await vi.waitFor(() => expect(h.view().status?.seq).toBe(7));
  fail({code:'NETWORK'});
  await check;
  expect(h.view().issue).toBe('');
  expect(h.view().status?.phase).toBe('current');
});
