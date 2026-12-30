type Pause = 'pointer' | 'keyboard' | 'busy' | 'menu';

export class AutoFold {
  private blockers = new Set<Pause>();
  private timer?: ReturnType<typeof setTimeout>;
  private armed = false;

  constructor(private hide: () => void) {}

  captured() {
    this.armed = true;
    this.schedule();
  }

  pause(reason: Pause, blocked: boolean) {
    if (this.blockers.has(reason) === blocked) return;
    if (blocked) this.blockers.add(reason);
    else this.blockers.delete(reason);
    this.schedule();
  }

  cancel() {
    this.armed = false;
    clearTimeout(this.timer);
  }

  private schedule() {
    clearTimeout(this.timer);
    if (this.armed && !this.blockers.size) {
      this.timer = setTimeout(() => {
        this.armed = false;
        this.hide();
      }, 6000);
    }
  }
}
