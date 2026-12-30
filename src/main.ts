import { mount } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { selectionId } from './lib/selection/region';
import App from './App.svelte';
import Overlay from './lib/selection/Overlay.svelte';

const target = document.getElementById('app')!;

// 외부에서 끌어온 파일을 열거나 웹뷰의 현재 문서로 이동하지 않는다.
window.addEventListener('dragover', event => {
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'none';
});
window.addEventListener('drop', event => event.preventDefault());

function start() {
  const label = getCurrentWindow().label;
  const requestId = selectionId(label);
  if (requestId !== null) {
    mount(Overlay, { target, props: { requestId } });
  } else if (label === 'card') {
    mount(App, { target });
  } else {
    throw new Error('지원하지 않는 창입니다.');
  }
}

try {
  start();
} catch {
  target.textContent = 'SnapperDrop 데스크톱 앱에서 열어 주세요.';
}
