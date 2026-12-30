import { emit } from '@tauri-apps/api/event';
import type { UpdateStatus } from '../../src/lib/ipc/update';

// 시험용 진입점에만 포함한다. 네트워크·파일·설치기·실제 재시작을 사용하지 않는다.
export function demoUpdates(demo: boolean, scenario: string | null, restart: () => void) {
  const enabled = demo || scenario !== null;
  let state: UpdateStatus = {
    seq:1, currentVersion:'0.1.0', phase:'idle', enabled:false,
    attemptId:null, nextVersion:null, notes:null, receivedBytes:0, totalBytes:null, error:null,
  };
  const copy = () => structuredClone(state);
  const reset = {attemptId:null, nextVersion:null, notes:null, receivedBytes:0, totalBytes:null};
  const set = async (changes: Partial<UpdateStatus>) => {
    state = {...state,error:null, ...changes, seq:state.seq+1};
    await emit('update-changed', {seq:state.seq});
    return copy();
  };
  const offer = () => set({phase:'available',attemptId:'u'+(state.seq+1),nextVersion:'0.1.1',
    receivedBytes:0,totalBytes:null,notes:scenario === 'plain' ? '<b>테스트</b> & <a>업데이트</a>' :
    '혼합 배율 화면에서 선택 영역의 경계를 더 정확하게 맞췄습니다.\n사진 묶음을 취소한 뒤 다시 끌 수 있습니다.'});
  const ready = () => set({phase:'ready',receivedBytes:4194304,totalBytes:4194304});
  const manual = async () => {
    if (!['idle','available','current','updated','failed'].includes(state.phase)) return copy();
    if (state.currentVersion === '0.1.1') return set({...reset, phase:'current'});
    if (scenario === 'offline') return set({...reset,phase:'failed',error:'NETWORK'});
    if (scenario === 'current') return set({...reset,phase:'current'});
    if (!demo) return offer();
    const current = await set({...reset,phase:'checking'});
    setTimeout(() => { if (state.phase === 'checking') void offer(); }, 500);
    return current;
  };
  const tray = async () => {
    if (state.phase === 'idle') await manual();
    await emit('update-opened');
  };
  if (enabled) Object.assign(window, {testUpdates:{ready, offer, tray}});
  const show = document.getElementById('preview-updates');
  if (show) show.onclick = () => {
    if (document.getElementById('app')?.hidden) document.getElementById('preview-reopen')?.click();
    void tray();
  };
  return {
    enabled,
    async invoke(cmd: string, args: {attemptId?:string;enabled?:boolean;confirmRestart?:boolean}) {
      if (!enabled) throw {code:'UNSUPPORTED'};
      if (cmd === 'get_update_status') return copy();
      if (cmd === 'check_update') return manual();
      if (cmd === 'set_update_checks') {
        const updated = await set({enabled:args.enabled});
        if (args.enabled && state.phase === 'idle') return manual();
        return updated;
      }
      if (!state.attemptId || args.attemptId !== state.attemptId) throw {code:'STALE_ATTEMPT'};
      if (cmd === 'cancel_update' && ['downloading','ready'].includes(state.phase)) return offer();
      if (cmd === 'download_update' && state.phase === 'available') {
        const id = state.attemptId;
        const snapshot = await set({phase:'downloading',receivedBytes:1048576,totalBytes:4194304});
        if (demo) for (const n of [2,3,4]) setTimeout(() => {
          if (state.attemptId !== id || state.phase !== 'downloading') return;
          if (n === 4) void ready();
          else void set({receivedBytes:n*1048576});
        }, (n-1)*650);
        return snapshot;
      }
      if (cmd === 'install_update' && state.phase === 'ready' && args.confirmRestart === true) {
        if (scenario === 'busy') return set({phase:'ready', attemptId:'u'+(state.seq+1),error:'BUSY'});
        if (scenario === 'withdrawn') return set({...reset,phase:'failed',error:'RELEASE_CHANGED'});
        if (scenario === 'recovery') return set({...reset,phase:'failed',error:'RESTART_FAILED'});
        const pending = await set({phase:'rechecking'});
        if (demo) setTimeout(() => {
          restart();
          void set({...reset, phase:'updated',currentVersion:'0.1.1'});
        }, 950);
        return pending;
      }
      throw {code:'INVALID_REQUEST'};
    },
  };
}
