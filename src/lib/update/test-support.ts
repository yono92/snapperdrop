import { vi } from 'vitest';
import type { UpdatePhase, UpdateStatus } from '../ipc';
import { UpdateSession, emptyUpdateView } from './session';

export function status(phase: UpdatePhase, seq = 1): UpdateStatus {
  const candidate = ['available','downloading','ready','rechecking','installing'].includes(phase);
  return {
    phase, seq, currentVersion: '0.1.9', enabled: false,
    attemptId: candidate ? 'u7' : null, nextVersion: candidate ? '0.1.10' : null,
    notes: candidate ? '화면 경계 수정' : null, receivedBytes: 0, totalBytes: null, error: null,
  };
}

export function harness(first: UpdateStatus) {
  let view = emptyUpdateView();
  let update: (seq: number) => void = () => {};
  let open: () => void = () => {};
  const stop = vi.fn();
  const show = vi.fn();
  const read = vi.fn(async () => first);
  const api = {
    status: read, check: vi.fn(async () => status('checking', 2)),
    enable: vi.fn(async (enabled: boolean) => ({ ...first, enabled, seq: 2 })),
    download: vi.fn(async (_id: string) => status('downloading', 2)),
    cancel: vi.fn(async (_id: string) => ({ ...status('available', 4), attemptId:'u9' })),
    install: vi.fn(async (_id: string) => status('rechecking', 6)),
    changed: async (fn: typeof update) => { update = fn; return stop; },
    opened: async (fn: typeof open) => { open = fn; return stop; },
  };
  const session = new UpdateSession(value => { view = value; }, show, api);
  return { api, session, show, stop, view: () => view, tray: () => open(),
    event: (next: UpdateStatus) => {
      read.mockResolvedValue(next);
      update(next.seq);
    } };
}
