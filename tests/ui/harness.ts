// 운영체제 창과 클립보드를 건드리지 않는 카드 시험용 진입점이다.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { preview } from './preview';
import { demoUpdates } from './update-mock';
import { compositions } from './composition-mock';
import type { Action, DesktopStatus, Draft, Job, Photo } from '../../src/lib/ipc';

const flags = new URLSearchParams(location.search);
const images = Object.entries(import.meta.glob<string>('../fixtures/*.png', {
  eager: true, query: '?inline', import: 'default',
})).sort(([a], [b]) => a.localeCompare(b)).map(([, url]) => {
  if (!url.startsWith('data:image/png;base64,')) throw Error('시험 PNG가 필요합니다.');
  const raw = atob(url.split(',')[1]);
  return Uint8Array.from(raw, c => c.charCodeAt(0)).buffer;
});

let seq = 1;
let next = 0;
const calls: { cmd: string; args: unknown }[] = [];
const jobs: Job[] = [];
let current: Job | undefined;
const editor = compositions(id => images[Number(id.split('-')[1])].slice(0));
let failComposition = flags.has('edit-fail');
const photo = (index: number): Photo => {
  const header = new DataView(images[index]);
  return { id: 'p' + ++next + '-' + index, widthPx: header.getUint32(16), heightPx: header.getUint32(20) };
};
function job(count: number): Job {
  return {
    id: 'j' + ++next, revision: 1, expiresAt: Date.now() + 600000,
    photos: Array.from({ length: count }, (_, i) => photo(i)),
  };
}
const demo = preview(() => {
  current = jobs[0];
  ++seq;
  void emit('recent-opened');
});
const count = demo?.count ?? Number(flags.get('count'));
if (Number.isInteger(count) && count > 0 && count <= 5) {
  current = job(count);
  jobs.push(current);
  for (let i = 1; i < (demo ? 5 : Math.min(Number(flags.get('jobs')), 5)); i++) {
    jobs.push({ ...job(i), expiresAt: Date.now() + 600000 - i * 60000 });
  }
}
const update = demoUpdates(!!demo, flags.get('updates'), () => {
  current = undefined;
  jobs.length = 0;
  void emit('state-changed', {seq:++seq});
  demo?.report('update_complete', 0);
});
const status: DesktopStatus = {
  tray: !flags.has('no-tray'), wayland: false, updates:update.enabled,
  capture: flags.has('conflict')
    ? { state: 'conflict', label: null, alternative: 'Ctrl+Shift+F7' }
    : { state: 'active', label: 'Ctrl+Shift+F9', alternative: null },
  recent: { state: 'active', label: 'Ctrl+Shift+F10', alternative: null },
};

mockWindows(!demo && flags.has('overlay') ? 'selection-23-0' : 'card');
mockIPC(async (cmd, payload) => {
  calls.push({ cmd, args: structuredClone(payload) });
  const args = payload as { mode?: string; action: Action; jobId: string; photoId: string; photoIds?: string[] };
  demo?.report(cmd, args?.photoIds?.length ?? 0);
  if (cmd.includes('update')) return update.invoke(cmd, payload as {attemptId?:string});
  switch (cmd) {
    case 'get_snapshot':
      return structuredClone({ seq, activeJobId: current?.id ?? null, jobs, busy: false });
    case 'read_thumbnail': {
      const source = jobs.find(j=>j.id===args.jobId);
      if (!source) throw {code:'STALE_JOB'};
      return editor.thumbnail(source,args.photoId);
    }
    case 'compose_photo':
      if (!current) throw {code:'STALE_JOB'};
      if (failComposition) { failComposition = false; throw {code:'STORAGE_FAILED'}; }
      await editor.compose(current,payload as Draft);
      return emit('state-changed',{seq:++seq});
    case 'restore_photos':
      if (!current) throw {code:'STALE_JOB'};
      editor.restore(current,args);
      return emit('state-changed',{seq:++seq});
    case 'desktop_status': return structuredClone(status);
    case 'try_shortcut':
      status[args.action] = { state: 'active', label: 'Ctrl+Shift+F7', alternative: null };
      return emit('desktop-changed');
    case 'start_drag': {
      const attemptId = ++seq;
      await emit('drag-finished', { attemptId, seq: ++seq, outcome: 'cancelled' });
      return { attemptId };
    }
    case 'begin_capture': {
      const requestId = ++seq;
      if (args.mode === 'new') {
        current = job(1);
        jobs.unshift(current);
        if (jobs.length > 5) jobs.pop();
      } else if (current && current.photos.length < 5) {
        current.photos.push(photo(current.photos.length));
        current.revision++;
      }
      await emit('capture-finished', { requestId, seq: ++seq, outcome: 'captured' });
      return { requestId };
    }
    case 'show_recent':
      current = jobs.find(j => j.id === args.jobId) ?? jobs[0];
      ++seq;
      return emit('recent-opened');
    case 'forget_job':
      jobs.splice(jobs.findIndex(j => j.id === args.jobId), 1);
      current = jobs[0];
      return emit('state-changed', { seq: ++seq });
    case 'remove_photo':
      if (current) {
        current.photos = current.photos.filter(p => p.id !== args.photoId);
        current.revision++;
        if (!current.photos.length) {
          jobs.splice(jobs.indexOf(current), 1);
          current = jobs[0];
        }
      }
      return emit('state-changed', { seq: ++seq });
    case 'card_ready': case 'copy_photo': case 'quit_app': case 'hide_card':
    case 'submit_region': case 'cancel_region':
      return;
    default: throw new Error('예상치 못한 IPC 명령');
  }
}, { shouldMockEvents: true });
Object.assign(window, { testCalls: calls });
void import('../../src/main');
