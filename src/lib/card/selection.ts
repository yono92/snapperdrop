import type { Job, Selection } from '../ipc';

export function select(job: Job, photoId?: string): Selection {
  const ids = job.photos.map(p => p.id);
  if (photoId === undefined ? ids.length < 2 : !ids.includes(photoId)) {
    throw new Error('유효하지 않은 사진 선택');
  }
  return {
    jobId: job.id, revision: job.revision,
    kind: photoId === undefined ? 'bundle' : 'single',
    photoIds: photoId === undefined ? ids : [photoId],
  };
}

type Position = Pick<PointerEvent, 'pointerId' | 'clientX' | 'clientY'>;

export function gesture() {
  let origin: Position | undefined;
  return {
    press(e: Position & Pick<PointerEvent, 'button' | 'isPrimary'>, draggable: boolean) {
      if (!draggable || !e.isPrimary || e.button !== 0) return false;
      origin = { pointerId: e.pointerId, clientX: e.clientX, clientY: e.clientY };
      return true;
    },
    move(e: Position & Pick<PointerEvent, 'buttons'>) {
      if (!origin || e.pointerId !== origin.pointerId) return false;
      if (!(e.buttons & 1)) { origin = undefined; return false; }
      if (Math.hypot(e.clientX - origin.clientX, e.clientY - origin.clientY) < 5) return false;
      origin = undefined;
      return true;
    },
    clear() { origin = undefined; },
  };
}

export function dragSource(node: HTMLButtonElement, start: () => void) {
  const drag = gesture();
  function press(event: PointerEvent) {
    if (!drag.press(event, !node.disabled)) return;
    try { node.setPointerCapture(event.pointerId); }
    catch { drag.clear(); }
  }
  function move(event: PointerEvent) {
    if (!drag.move(event)) return;
    if (node.hasPointerCapture(event.pointerId)) node.releasePointerCapture(event.pointerId);
    start();
  }
  node.addEventListener('pointerdown', press);
  node.addEventListener('pointermove', move);
  node.addEventListener('lostpointercapture', drag.clear);
  node.addEventListener('pointerup', drag.clear);
  node.addEventListener('pointercancel', drag.clear);
  return {
    update(next: () => void) { start = next; },
    destroy() {
      node.removeEventListener('pointerdown', press);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('lostpointercapture', drag.clear);
      node.removeEventListener('pointerup', drag.clear);
      node.removeEventListener('pointercancel', drag.clear);
    },
  };
}
