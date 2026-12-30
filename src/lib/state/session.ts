import {
  capture, cardReady, copyPhoto, forgetJob, getSnapshot, hideCard, message, onCapture, onChange, onFinish,
  onRecent, readThumbnail, removePhoto, showRecent, startDrag,
  composePhoto, restorePhotos, type Draft, type CaptureResult, type Finish, type Job, type Selection,
} from '../ipc';
import { DragState } from './drag';
import { AutoFold } from './fold';

export type ViewState = {
  jobs: Job[];
  job?: Job;
  urls: string[];
  busy: boolean;
  dragging: boolean;
  loading: boolean;
  menu: boolean;
  notice: string;
  error: string;
  added?: string;
};

export function initialView(): ViewState {
  return {
    jobs: [], urls: [], busy: false, loading: true, menu: false, dragging: false,
    notice: '', error: '',
  };
}

export class CardSession {
  private state = initialView();
  private drag = new DragState();
  private seq = 0;
  private captureSeq = 0;
  private reading = 0;
  private connection = 0;
  private stops: (() => void)[] = [];
  private disposed = false;
  private acting = false;
  private submission = 0;
  private animate = false;
  readonly fold = new AutoFold(() => { void this.hide(); });

  constructor(private render: (view: ViewState) => void, private reveal: () => void = () => {}) {}

  private update(fields: Partial<ViewState>) {
    if (this.disposed) return;
    const busy = this.acting || this.drag.busy;
    this.state = { ...this.state, ...fields, busy };
    this.fold.pause('busy', busy || this.state.loading);
    this.render(this.state);
  }

  private revoke() {
    for (const url of this.state.urls) URL.revokeObjectURL(url);
  }

  private disconnect() {
    for (const stop of this.stops.splice(0)) stop();
  }

  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.fold.cancel();
    this.disconnect();
    this.revoke();
  }

  menu(open: boolean) {
    this.fold.pause('menu', open);
    this.update({ menu: open });
  }

  edit() {
    this.fold.cancel();
    this.update({notice:'',menu:false});
  }

  async connect() {
    const version = ++this.connection;
    this.disconnect();
    this.update({ loading: true, error: '' });
    const subscriptions = [
      () => onFinish(event => this.finished(event)),
      () => onCapture(event => this.captured(event)),
      () => onRecent(() => {
        this.reveal();
        this.fold.cancel();
        this.menu(false);
        this.update({ notice: '', added: undefined });
        void this.refresh();
      }),
      () => onChange(seq => { if (seq > this.seq) void this.refresh(); }),
    ];
    try {
      for (const subscribe of subscriptions) {
        const stop = await subscribe();
        if (this.disposed || this.connection !== version) return stop();
        this.stops.push(stop);
      }
      await this.refresh();
      if (!this.disposed && this.connection === version && !this.state.error) await cardReady();
    } catch (reason) {
      if (this.disposed || this.connection !== version) return;
      this.disconnect();
      this.update({ error: message(reason), loading: false });
    }
  }

  async refresh() {
    if (this.disposed) return;
    const ticket = ++this.reading;
    const superseded = () => this.disposed || ticket !== this.reading;
    try {
      const s = await getSnapshot();
      if (superseded() || s.seq < this.seq || !this.drag.sync(s.seq, s.busy)) return;
      this.seq = s.seq;
      const job = s.jobs.find(item => item.id === s.activeJobId);
      const common = { jobs: s.jobs, error: '', dragging: this.state.dragging && this.drag.busy };
      if (!job) {
        this.fold.cancel();
        this.revoke();
        this.update({ ...common, job: undefined, urls: [], loading: false, added: undefined });
        return;
      }
      const prev = this.state.job;
      if (prev?.id === job.id && prev.revision === job.revision) {
        this.update({ ...common, loading: false });
        return;
      }
      // 결과 전환 중 원본 축소본이 한 프레임이라도 다시 노출되지 않게 한다.
      if (job.result && prev?.id === job.id) {
        this.revoke();
        this.update({ ...common, job:undefined, urls:[], loading:true, added:undefined });
      } else {
        this.update({ loading: true });
      }
      const data = await Promise.all(job.photos.map(photo => readThumbnail(job.id, photo.id)));
      if (superseded()) return;
      const urls: string[] = [];
      try {
        for (const buffer of data) {
          urls.push(URL.createObjectURL(new Blob([buffer], { type: 'image/png' })));
        }
      } catch (reason) {
        for (const url of urls) URL.revokeObjectURL(url);
        throw reason;
      }
      const appended = this.animate && prev?.id === job.id && job.photos.length > prev.photos.length;
      this.animate = false;
      this.revoke();
      this.update({ ...common, job, urls, added: appended ? job.photos.at(-1)?.id : undefined,
        loading: false });
    } catch (reason) {
      if (superseded()) return;
      this.fold.cancel();
      this.revoke();
      this.update({ job: undefined, jobs: [], urls: [], error: message(reason), loading: false });
    }
  }

  private captured(event: CaptureResult) {
    if (this.disposed || event.seq < this.seq || event.seq <= this.captureSeq) return;
    this.reveal();
    this.seq = this.captureSeq = event.seq;
    this.menu(false);
    this.animate = event.outcome === 'captured';
    if (this.animate) this.fold.captured();
    else this.fold.cancel();
    this.update({ notice: event.outcome === 'failed' ? message(event)
      : event.outcome === 'cancelled' ? '촬영을 취소했습니다.' : '' });
    void this.refresh();
  }

  private finished(event: Finish) {
    if (this.disposed || !this.drag.finish(event)) return;
    this.seq = Math.max(this.seq, event.seq);
    this.fold.cancel();
    this.update({ dragging: false, notice: event.outcome === 'cancelled'
      ? '취소했습니다. 같은 사진을 다시 끌어 보세요.'
      : event.outcome === 'failed' ? message({ code: 'DRAG_FAILED' }) : '' });
    void this.refresh();
  }

  async send(selection: Selection) {
    if (this.disposed || this.acting || this.state.loading || !this.drag.begin()) return;
    const submission = ++this.submission;
    this.fold.cancel();
    this.update({ notice: '', dragging: true });
    try {
      const accepted = await startDrag(selection);
      if (this.disposed || submission !== this.submission) return;
      this.drag.accept(accepted.attemptId);
      this.update({ dragging: this.drag.busy });
    } catch (reason) {
      if (this.disposed || submission !== this.submission) return;
      this.drag.reject();
      this.update({ notice: message(reason), dragging: false });
      await this.refresh();
    }
  }

  private async act(task: () => Promise<unknown>, confirmation = '') {
    if (this.disposed || this.state.busy || this.state.loading) return;
    this.acting = true;
    this.fold.cancel();
    this.update({ notice: '' });
    try {
      await task();
      if (confirmation) this.update({ notice: confirmation });
    } catch (reason) {
      this.update({ notice: message(reason) });
    } finally {
      await this.refresh();
      this.acting = false;
      this.update({});
    }
  }

  async hide() {
    if (this.disposed || this.state.busy) return;
    this.fold.cancel();
    this.menu(false);
    try { await hideCard(); }
    catch (reason) { this.update({ notice: message(reason) }); }
  }

  capture(job?: Job) {
    this.menu(false);
    return this.act(() => capture(job));
  }
  open(jobId?: string) {
    this.menu(false);
    return this.act(() => showRecent(jobId));
  }
  copy(job: Job, id: string) {
    return this.act(() => copyPhoto(job, id), '원본 크기로 복사했습니다.');
  }
  remove(job: Job, id: string) {
    return this.act(() => removePhoto(job, id), '사진을 뺐습니다.');
  }
  compose(draft: Draft) {
    return this.act(() => composePhoto(draft), '결과 한 장만 끌거나 복사할 수 있어요.');
  }
  restore(job: Job) {
    return this.act(() => restorePhotos(job), '원본을 다시 표시합니다.');
  }
  forget(job: Job) {
    this.menu(false);
    return this.act(() => forgetJob(job), '기록에서 지웠습니다.');
  }
}
