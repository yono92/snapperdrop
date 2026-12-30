import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { binding, fallback } from './status';
import { cardReady, desktopStatus, tryShortcut, quitApp, type DesktopStatus, type Key } from '../ipc';

const good: Key = { state: 'active', label: 'Ctrl+Shift+F10', alternative: null };
const status: DesktopStatus = { tray: true, wayland: false, capture: good, recent: good };

beforeEach(() => vi.stubGlobal('window', { crypto: globalThis.crypto }));
afterEach(() => { clearMocks(); vi.unstubAllGlobals(); });

test('등록 완료 상태만 실제 단축키로 표시한다', () => {
  expect(binding(good)).toBe(good.label);
  for (const state of ['conflict','unavailable','pending','denied','closed'] as const) {
    expect(binding({...good, state})).not.toContain('Ctrl');
  }
  expect(binding({ ...good, label: null })).not.toContain('null');
});

test('메뉴와 단축키 상태에 따라 다른 시작 경로를 안내한다', () => {
  expect(fallback(status)).toBe('');
  const trouble: DesktopStatus = { ...status, capture: {...good, state:'unavailable'} };
  expect(fallback(trouble)).toContain('트레이');
  expect(fallback({...trouble, tray:false})).toContain('카드');
  expect(fallback({...trouble, wayland:true})).toContain('실행기');
});

test('권한 요청에 파일명이나 임의 키 조합을 보내지 않는다', async () => {
  const calls: unknown[] = [];
  mockIPC((cmd, args) => { calls.push([cmd, args]); });
  await cardReady();
  await desktopStatus();
  await tryShortcut('capture');
  await tryShortcut('recent');
  await quitApp();
  expect(calls).toEqual([
    ['card_ready', {}], ['desktop_status', {}],
    ['try_shortcut', { action:'capture' }], ['try_shortcut', { action:'recent' }],
    ['quit_app', {}],
  ]);
});
