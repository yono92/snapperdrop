import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type UpdatePhase = 'idle' | 'checking' | 'current' | 'available' | 'downloading' |
  'ready' | 'rechecking' | 'installing' | 'failed' | 'updated';
export type UpdateFault = 'FORBIDDEN' | 'INVALID_REQUEST' | 'UNSUPPORTED' | 'BUSY' |
  'STALE_ATTEMPT' | 'NETWORK' | 'TIMEOUT' | 'STORAGE_FAILED' | 'INVALID_RELEASE' | 'UNTRUSTED' |
  'RELEASE_CHANGED' | 'INSTALL_FAILED' | 'RESTART_FAILED';

export type UpdateStatus = {
  seq: number;
  phase: UpdatePhase;
  currentVersion: string;
  enabled: boolean;
  attemptId: string | null;
  nextVersion: string | null;
  notes: string | null;
  receivedBytes: number;
  totalBytes: number | null;
  error: UpdateFault | null;
};

export const updates = {
  status: () => invoke<UpdateStatus>('get_update_status', {}),
  check: () => invoke<UpdateStatus>('check_update', {}),
  enable: (enabled: boolean) => invoke<UpdateStatus>('set_update_checks', { enabled }),
  download: (attemptId: string) => invoke<UpdateStatus>('download_update', { attemptId }),
  cancel: (attemptId: string) => invoke<UpdateStatus>('cancel_update', { attemptId }),
  install: (attemptId: string) => invoke<UpdateStatus>('install_update', { attemptId, confirmRestart: true }),
  changed: (sync: (seq: number) => void) =>
    listen<{seq: number}>('update-changed', ({payload}) => sync(payload.seq)),
  opened: (open: () => void) => listen('update-opened', open),
};
