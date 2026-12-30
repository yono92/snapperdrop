import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Region } from '../selection/region';

export type Photo = { id: string; widthPx: number; heightPx: number };
export type Job = {
  id: string; revision: number; photos: Photo[]; expiresAt: number;
  result?: 'annotated' | 'combined';
};
export type Layout = 'single' | 'vertical' | 'horizontal';
export type Mark = { kind:'arrow' | 'mask'; x1:number; y1:number; x2:number; y2:number };
export type Draft = {
  jobId: string; revision: number; layout: Layout; photoIds: string[]; marks: Mark[];
};
export type Snapshot = { seq: number; activeJobId: string | null; jobs: Job[]; busy: boolean };
export type Selection = {
  jobId: string;
  revision: number;
  kind: 'single' | 'bundle';
  photoIds: string[];
};
export type Finish = {
  seq: number;
  attemptId: number;
  outcome: 'dropped' | 'cancelled' | 'failed';
};
export type CaptureResult = {
  seq: number;
  requestId: number;
  outcome: 'captured' | 'cancelled' | 'failed';
  code?: string | null;
};
export type Action = 'capture' | 'recent';
export type Key = {
  state: 'pending' | 'active' | 'conflict' | 'unavailable' | 'denied' | 'closed';
  label: string | null;
  alternative: string | null;
};
export type DesktopStatus = { tray: boolean; wayland: boolean; capture: Key; recent: Key; updates?: boolean };
export * from './update';
export const cardReady = () => invoke<void>('card_ready', {});
export const desktopStatus = () => invoke<DesktopStatus>('desktop_status', {});
export const tryShortcut = (action: Action) => invoke<void>('try_shortcut', { action });
export const quitApp = () => invoke<void>('quit_app', {});
export const onDesktopChange = (update: () => void) => listen('desktop-changed', update);

export const getSnapshot = () => invoke<Snapshot>('get_snapshot', {});
export const readThumbnail = (jobId: string, photoId: string) =>
  invoke<ArrayBuffer>('read_thumbnail', { jobId, photoId });
export const startDrag = (selection: Selection) =>
  invoke<{ attemptId: number }>('start_drag', selection);
export const hideCard = () => invoke<void>('hide_card', {});
const ref = (job: Job) => ({ jobId: job.id, revision: job.revision });
export const capture = (job?: Job) => invoke<{ requestId: number }>('begin_capture',
  job ? { mode: 'append', ...ref(job) } : { mode: 'new' });
export const finishRegion = (requestId: number, rect: Region | null) => rect
  ? invoke<void>('submit_region', {
      requestId, rect: { x1: rect.x1, x2: rect.x2, y1: rect.y1, y2: rect.y2 },
    })
  : invoke<void>('cancel_region', { requestId });
export const copyPhoto = (job: Job, photoId: string) =>
  invoke<void>('copy_photo', { ...ref(job), photoId });
export const removePhoto = (job: Job, photoId: string) =>
  invoke<void>('remove_photo', { ...ref(job), photoId });
export const forgetJob = (job: Job) => invoke<void>('forget_job', ref(job));
export const composePhoto = (draft: Draft) => invoke<void>('compose_photo', {
  jobId:draft.jobId, revision:draft.revision, layout:draft.layout, photoIds:[...draft.photoIds],
  marks:draft.marks.map(({kind,x1,y1,x2,y2}) => ({kind,x1,y1,x2,y2})),
});
export const restorePhotos = (job: Job) =>
  invoke<void>('restore_photos', {...ref(job),confirmReveal:true});
export const showRecent = (jobId?: string) => invoke<void>('show_recent', jobId ? { jobId } : {});
export const onChange = (refresh: (seq: number) => void) =>
  listen<{ seq: number }>('state-changed', ({ payload }) => refresh(payload.seq));
export const onFinish = (finish: (event: Finish) => void) =>
  listen<Finish>('drag-finished', ({ payload }) => finish(payload));
export const onCapture = (done: (event: CaptureResult) => void) =>
  listen<CaptureResult>('capture-finished', ({ payload }) => done(payload));
export const onRecent = (show: () => void) => listen('recent-opened', show);

const messages = {
  COMPOSITION_TOO_LARGE: '결과가 너무 큽니다. 사진 한 장이나 다른 배치를 선택하세요.',
  BUSY: '진행 중인 작업을 먼저 마쳐 주세요.',
  STALE_JOB: '사진이 바뀌었거나 만료됐습니다. 최근 목록을 확인해 주세요.',
  INVALID_SELECTION: '사진을 다시 선택해 주세요.',
  FILE_UNAVAILABLE: '원본 PNG를 찾을 수 없습니다. 다시 촬영해 주세요.',
  FORBIDDEN: '이 창에서는 사진을 전달할 수 없습니다.',
  DRAG_FAILED: '드래그를 시작할 수 없습니다. 다시 끌어 보세요.',
  STORAGE_FAILED: '사진을 준비할 수 없습니다. 저장 공간을 확인해 주세요.',
  PERMISSION_DENIED: '화면 캡처가 거부됐습니다. 시스템 설정에서 권한을 허용한 뒤 다시 시도해 주세요.',
  AREA_UNAVAILABLE: '이 환경에서 영역 선택을 쓸 수 없습니다. 디스플레이 또는 시스템 포털 설정을 확인해 주세요.',
  DISPLAY_CHANGED: '화면 구성이 바뀌었습니다. 같은 모니터 안에서 다시 선택해 주세요.',
  PIXEL_ALIGNMENT: '화면 배율과 선택 경계가 맞지 않습니다. 모서리를 조금 옮겨 다시 선택해 주세요.',
  CAPTURE_FAILED: '촬영하지 못했습니다. 화면 권한을 확인하고 다시 시도해 주세요.',
  WINDOW_FAILED: '창을 열지 못했습니다. 다시 시도해 주세요.',
  CLIPBOARD_FAILED: '클립보드에 복사하지 못했습니다. 다시 시도해 주세요.',
  CANCELLED: '촬영을 취소했습니다.',
};
export function message(error: unknown): string {
  const code = (error as { code?: unknown } | null)?.code;
  return typeof code === 'string' && Object.hasOwn(messages, code)
    ? messages[code as keyof typeof messages] : '카드와 연결할 수 없습니다. 다시 시도해 주세요.';
}
