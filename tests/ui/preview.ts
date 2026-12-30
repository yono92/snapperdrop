// 실제 앱과 분리된 오프라인 체험 화면. 로컬 파일 하나 안에서만 동작한다.
export function preview(reopen: () => void) {
  if (!document.getElementById('snapper-demo')) return;
  const app = document.getElementById('app')!;
  const status = document.getElementById('preview-status')!;
  const hidden = document.getElementById('hidden-card')!;
  const label = document.getElementById('preview-hidden')!;
  const scenes = [...document.querySelectorAll<HTMLButtonElement>('button[data-scene]')];
  const params = new URLSearchParams(location.search);
  const chosen = params.get('count') ?? '3';
  for (const button of scenes) {
    const scene = button.dataset.scene!;
    button.setAttribute('aria-pressed', String(scene === chosen));
    button.onclick = () => {
      location.search = '?count=' + scene + '&jobs=5' + (scene === '5' ? '&conflict' : '');
    };
  }
  let ended = false;
  document.getElementById('preview-reopen')!.onclick = () => {
    if (ended) { location.reload(); return; }
    app.hidden = false;
    hidden.hidden = true;
    status.textContent = '최근 사진을 다시 열었습니다.';
    reopen();
  };
  return {
    count: Number(chosen),
    report(cmd: string, photos: number) {
      if (cmd === 'start_drag') status.textContent = 'PNG ' + photos + '장 선택 · 체험용 드래그가 끝났습니다.';
      if (cmd === 'copy_photo') status.textContent = '복사를 시연했습니다. 클립보드는 그대로입니다.';
      if (cmd === 'compose_photo') status.textContent = '합성 사진으로 결과 한 장을 만듭니다.';
      if (cmd === 'restore_photos') status.textContent = '편집 전 사진을 다시 표시합니다.';
      if (cmd === 'begin_capture') status.textContent = '합성 사진을 추가했습니다.';
      if (cmd === 'check_update') status.textContent = '모의 배포 정보로 새 버전을 확인합니다.';
      if (cmd === 'download_update') status.textContent = '다운로드 시연 중입니다. 실제 파일은 받지 않습니다.';
      if (cmd === 'cancel_update') status.textContent = '받은 모의 데이터를 비우고 현재 작업을 유지했습니다.';
      if (cmd === 'install_update') status.textContent = '설치 전 재확인과 재시작을 시연합니다.';
      if (cmd === 'update_complete') status.textContent = '체험 완료 · 업데이트 후 최근 목록이 비워졌습니다.';
      if (cmd === 'hide_card' || cmd === 'quit_app') {
        ended = cmd === 'quit_app';
        label.textContent = ended ? '체험을 종료했습니다.' : '카드를 접었습니다.';
        app.hidden = true;
        hidden.hidden = false;
        status.textContent = ended ? '다시 열면 처음 상태로 돌아갑니다.' : '카드를 닫아도 최근 작업은 남아 있습니다.';
      }
    },
  };
}
