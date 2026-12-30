import type { Finish } from '../ipc';

// 001의 attemptId는 Rust가 시도를 예약할 때 부여한 seq다.
export class DragState {
  private latest = 0;
  private ended = 0;
  private pending = false;
  private active = 0;
  private remoteBusy = false;
  private awaitingNotice = 0;

  get busy() { return this.pending || this.active !== 0 || this.remoteBusy; }

  begin() {
    if (this.busy) return false;
    this.awaitingNotice = 0;
    this.pending = true;
    return true;
  }

  accept(id: number) {
    if (id <= this.ended || id < this.latest) return;
    this.pending = false;
    this.active = id;
    this.latest = id;
  }

  reject() {
    this.pending = false;
    this.active = 0;
  }

  finish({ attemptId, seq }: Finish) {
    // 상태 조회가 콜백보다 먼저 도착해도 그 시도의 취소 안내를 한 번만 표시한다.
    if (this.awaitingNotice && attemptId === this.awaitingNotice && seq === this.latest && !this.busy) {
      this.awaitingNotice = 0;
      return true;
    }
    if (seq < this.latest || attemptId <= this.ended || (this.active && this.active !== attemptId)) {
      return false;
    }
    this.latest = seq;
    this.awaitingNotice = 0;
    this.ended = attemptId;
    this.remoteBusy = false;
    this.reject();
    return true;
  }

  sync(seq: number, busy: boolean) {
    if (seq < this.latest) return false;
    if (!busy && seq > this.latest) {
      this.awaitingNotice = this.active || (this.pending ? seq - 1 : 0);
      this.ended = Math.max(this.ended, seq - 1);
      this.reject();
    }
    this.latest = seq;
    this.remoteBusy = busy;
    return true;
  }
}
