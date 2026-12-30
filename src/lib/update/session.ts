import { updates, type UpdateFault, type UpdateStatus } from '../ipc/update';

export const restartWarning = '설치하면 최근 캡처 목록이 비워집니다. 필요한 사진을 먼저 저장하세요.';

const guidance: Record<UpdateFault, string> = {
  FORBIDDEN: '이 창에서는 업데이트를 사용할 수 없습니다.',
  INVALID_REQUEST: '업데이트 상태를 다시 확인하세요.',
  UNSUPPORTED: '이 설치본에서는 업데이트를 사용할 수 없습니다.',
  BUSY: '진행 중인 작업을 마치고 설치를 다시 선택하세요.',
  STALE_ATTEMPT: '대상 버전이 바뀌었습니다. 다시 확인하세요.',
  NETWORK: '인터넷 연결을 확인한 뒤 다시 시도하세요.',
  TIMEOUT: '응답 시간이 초과됐습니다. 연결을 확인하고 다시 시도하세요.',
  STORAGE_FAILED: '저장 공간과 설정 폴더의 쓰기 권한을 확인하세요.',
  INVALID_RELEASE: '배포 정보가 올바르지 않습니다. 다음 배포를 기다려 주세요.',
  UNTRUSTED: '설치 파일의 서명 또는 버전을 확인할 수 없어 설치를 중단했습니다.',
  RELEASE_CHANGED: '배포가 변경되거나 철회됐습니다. 최신 버전을 다시 확인하세요.',
  INSTALL_FAILED: '설치기를 시작하지 못했습니다. 현재 버전을 계속 쓰거나 공식 설치본으로 복구하세요.',
  RESTART_FAILED: '새 버전 실행을 확인하지 못했습니다. 공식 배포처의 복구 안내를 따르세요.',
};

export function faultText(code: unknown) {
  return typeof code === 'string' && Object.hasOwn(guidance, code) ? guidance[code as UpdateFault] :
    '업데이트 상태를 읽지 못했습니다. 다시 확인하세요.';
}

export function title(s: UpdateStatus) {
  return {
    idle: '업데이트 확인', checking: '새 버전 확인 중', current: '최신 버전입니다',
    available: '새 버전을 사용할 수 있어요', downloading: '설치 파일을 받는 중',
    ready: '설치 준비 완료', rechecking: '설치 전 최종 확인 중', installing: '설치기 시작 중',
    failed: s.error === 'RESTART_FAILED' ? '재시작 확인 실패' :
      s.error === 'INSTALL_FAILED' ? '설치 실패' : '업데이트 확인 실패',
    updated: '업데이트 완료',
  }[s.phase];
}

export function progressText(s: UpdateStatus) {
  const size = (n: number) => (n / (1024 * 1024)).toFixed(1) + ' MB';
  if (!s.totalBytes) return size(s.receivedBytes) + ' 받음';
  const percent = Math.floor(100 * s.receivedBytes / s.totalBytes);
  return percent + '% · ' + size(s.receivedBytes) + ' / ' + size(s.totalBytes);
}

export type UpdateView = {
  status: UpdateStatus | null; pending: boolean; issue: string; confirm: string | null;
};
export function emptyUpdateView(): UpdateView {
  return { status:null, pending:false, issue:'', confirm:null };
}

export class UpdateSession {
  private state = emptyUpdateView();
  private stops: (() => void)[] = [];
  private disposed = false;
  private request = 0;
  private connecting = false;

  constructor(private render: (v: UpdateView) => void, private open: () => void, private api = updates) {}

  private set(fields: Partial<UpdateView>) {
    if (this.disposed) return;
    this.state = { ...this.state, ...fields };
    this.render(this.state);
  }
  private accept(status: UpdateStatus) {
    if (this.disposed || !Number.isSafeInteger(status.seq) || status.seq < (this.state.status?.seq ?? 0)) return;
    const confirm = status.phase === 'ready' && status.attemptId === this.state.confirm &&
      status.nextVersion === this.state.status?.nextVersion ? this.state.confirm : null;
    this.set({ status, confirm, issue:'' });
  }
  async connect() {
    if (this.connecting || this.disposed || this.stops.length) return;
    this.connecting = true;
    try {
      const changed = await this.api.changed(seq => {
        if (!this.disposed && seq > (this.state.status?.seq ?? 0)) void this.refresh();
      });
      if (this.disposed) return changed();
      this.stops.push(changed);
      const opened = await this.api.opened(() => {
        if (this.disposed) return;
        this.dismiss();
        this.open();
        void this.refresh();
      });
      if (this.disposed) return opened();
      this.stops.push(opened);
      await this.refresh();
    } catch {
      for (const stop of this.stops.splice(0)) stop();
      this.set({issue:faultText(null)});
    } finally { this.connecting = false; }
  }
  dispose() {
    this.disposed = true;
    for (const stop of this.stops.splice(0)) stop();
  }
  async refresh() {
    if (this.disposed) return;
    const id = ++this.request;
    try {
      const status = await this.api.status();
      if (id === this.request || status.seq > (this.state.status?.seq ?? 0)) this.accept(status);
    } catch (e) {
      if (id === this.request) this.set({issue:faultText((e as {code?:unknown})?.code)});
    }
  }
  private async act(task: () => Promise<UpdateStatus>) {
    if (this.disposed || this.state.pending) return false;
    const id = ++this.request;
    const prior = this.state.status?.seq ?? 0;
    this.set({pending:true, issue:'', confirm:null});
    try {
      this.accept(await task());
      return true;
    } catch (e) {
      const code = (e as {code?:unknown})?.code;
      if (id !== this.request && (this.state.status?.seq ?? 0) > prior) return false;
      if (code === 'STALE_ATTEMPT' || code === 'BUSY' || code === 'STORAGE_FAILED') await this.refresh();
      if ((this.state.status?.seq ?? 0) <= prior) this.set({issue:faultText(code)});
      return false;
    } finally { this.set({pending:false}); }
  }
  dismiss() { this.set({confirm:null, issue:''}); }
  interruptApproval() {
    if (this.state.confirm) this.set({confirm:null, issue:faultText('BUSY')});
  }
  async check() {
    if (['checking','downloading','ready','rechecking','installing'].includes(this.state.status?.phase ?? '')) return;
    await this.act(this.api.check);
  }
  async enable(enabled: boolean) { await this.act(() => this.api.enable(enabled)); }
  async download() {
    const s = this.state.status;
    if (s?.phase === 'available' && s.attemptId) await this.act(() => this.api.download(s.attemptId!));
  }
  async cancel() {
    const s = this.state.status;
    if (!s?.attemptId || !['downloading','ready'].includes(s.phase)) return false;
    return this.act(() => this.api.cancel(s.attemptId!));
  }
  async defer() {
    if (this.state.pending) return false;
    this.dismiss();
    return this.state.status?.phase === 'ready' ? this.cancel() : true;
  }
  ask() {
    const s = this.state.status;
    if (s?.phase === 'ready' && !this.state.pending) this.set({confirm:s.attemptId, issue:''});
  }
  async approve(busy: boolean) {
    const s = this.state.status;
    if (!s?.attemptId || this.state.confirm !== s.attemptId || s.phase !== 'ready') return;
    if (busy) { this.set({confirm:null, issue:faultText('BUSY')}); return; }
    await this.act(() => this.api.install(s.attemptId!));
  }
}
