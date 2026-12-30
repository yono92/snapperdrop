import type { DesktopStatus, Key } from '../ipc';

export function binding(key: Key): string {
  switch (key.state) {
    case 'active': return key.label || '등록 상태 확인 필요';
    case 'pending': return '등록 확인 중';
    case 'conflict': return '단축키 등록 실패';
    case 'closed': return '키 연결 종료';
    case 'denied': return '키 등록 거부됨';
    default: return '사용할 수 없음';
  }
}

export function fallback(status: DesktopStatus): string {
  if ([status.capture, status.recent].every(key => key.state === 'active')) return '';
  if (status.wayland) return '앱 실행기에서 영역 캡처와 최근 캡처 열기를 선택할 수 있습니다.';
  return status.tray ? '단축키가 작동하지 않으면 트레이 메뉴를 사용하세요.'
    : '앱을 다시 실행하면 카드에서 촬영과 최근 열기를 사용할 수 있습니다.';
}
