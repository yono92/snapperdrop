import { expect, test } from 'vitest';
import { harness, status } from './test-support';
import { faultText, title } from './session';

test('설치·재시작 실패를 성공으로 보이지 않고 설치기를 다시 부르지 않는다', async () => {
  for (const error of ['RESTART_FAILED','INSTALL_FAILED'] as const) {
    const h = harness({...status('failed'), error});
    await h.session.connect();
    await h.session.refresh();
    expect(faultText(error)).toContain('복구');
    expect(title(h.view().status!)).toContain('실패');
    expect(h.api.install).not.toHaveBeenCalled();
    expect(h.api.check).not.toHaveBeenCalled();
  }
  expect(title(status('updated'))).toContain('완료');
});

test('서명·철회·용량·네트워크 오류와 알 수 없는 원문은 안전한 고정 안내만 쓴다', async () => {
  const h = harness(status('idle'));
  await h.session.connect();
  h.api.check.mockRejectedValue({ code:'STORAGE_FAILED', message:'C:/private/secret.png' });
  await h.session.check();
  expect(h.view().issue).toContain('저장');
  expect(h.view().issue).not.toContain('secret');
  expect(faultText('UNTRUSTED')).toContain('서명');
  expect(faultText('RELEASE_CHANGED')).toContain('철회');
  expect(faultText('TIMEOUT')).toContain('시간');
  expect(faultText('NETWORK')).toContain('연결');
});
