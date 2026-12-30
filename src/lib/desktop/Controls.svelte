<script lang="ts">
  import { binding, fallback } from './status';
  import { message, tryShortcut, quitApp, type DesktopStatus, type Action } from '../ipc';
  import Icon from '../Icon.svelte';
  import { title, type UpdateView } from '../update/session';

  let { status, refresh, busy, hasJobs, update, showUpdates }: {
    status: DesktopStatus | null; refresh: () => Promise<void>; busy: boolean; hasJobs: boolean;
    update: UpdateView; showUpdates: () => void;
  } = $props();
  let error = $state('');
  let pending = $state(false);
  let confirmExit = $state(false);
  const actions: Action[] = ['capture', 'recent'];

  async function retry(action: Action) {
    if (pending || busy) return;
    pending = true;
    error = '';
    try { await tryShortcut(action); }
    catch (reason) { error = message(reason); }
    finally { await refresh(); pending = false; }
  }

  async function quit() {
    if (hasJobs && !confirmExit) { confirmExit = true; return; }
    try { await quitApp(); }
    catch (reason) { error = message(reason); confirmExit = false; }
  }
</script>

<section aria-labelledby="controls-title">
  <h2 id="controls-title">단축키와 실행</h2>
  {#if status}
    <ul>
      {#each actions as action}
        {@const key = status[action]}
        <li>
          <div>
            <span>{action === 'capture' ? '영역 캡처' : '최근 캡처 열기'}</span>
            {#if key.state === 'active'}<kbd>{binding(key)}</kbd>
            {:else}<strong>{binding(key)}</strong>{/if}
          </div>
          {#if key.alternative}
            <button class="link" disabled={pending || busy} onclick={() => retry(action)}>
              {key.alternative} 사용
            </button>
          {/if}
        </li>
      {/each}
    </ul>
    <p>{fallback(status) || (status.tray
      ? '트레이 메뉴에서도 캡처와 최근 열기를 실행할 수 있어요.'
      : '앱을 다시 실행하면 가장 최근 사진을 열 수 있어요.')}</p>
    {#if status.updates}
      <button class="update" aria-label="업데이트 설정" onclick={showUpdates}>
        <Icon name="download" size={18} />
        <span>업데이트 {update.status ? '· v' + update.status.currentVersion : ''}</span>
        <small>{update.status ? title(update.status) : '상태 확인'}</small>
      </button>
    {/if}
  {:else}
    <p>단축키 상태를 확인하지 못했습니다.</p>
    <button class="link" onclick={refresh}>다시 확인</button>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  <div class="exit">
    {#if confirmExit}
      <p>종료하면 최근 기록이 모두 지워집니다.</p>
      <button class="link" onclick={() => confirmExit = false}>취소</button>
    {/if}
    <button class="quit" disabled={busy || pending} onclick={quit}>
      <Icon name="power" size={16} /> {confirmExit ? '종료하기' : 'SnapperDrop 종료'}
    </button>
  </div>
</section>

<style>
  section { min-height: 0; display: flex; flex-direction: column; overflow: auto; gap: 12px; padding: 3px; }
  h2 { font-size: 19px; margin: 0; letter-spacing: -.5px; }
  ul { display: grid; gap: 9px; padding: 0; margin: 0; list-style: none; }
  li { text-align: right; padding: 12px; border-radius: 12px; background: var(--surface); font-size: 13px; }
  li > div { display: flex; justify-content: space-between; align-items: center; gap: 7px; }
  li span { font-weight: 650; white-space: nowrap; }
  kbd { border-radius: 6px; padding: 3px 8px; background: var(--panel); font-size: 12px; overflow-wrap: anywhere; }
  strong { color: var(--muted); font-size: 12px; }
  .link { text-decoration: underline; text-underline-offset: 3px; color: var(--ink); font-size: 12px; padding: 5px; }
  li .link { margin-top: 4px; }
  p { color: var(--muted); margin: 0; font-size: 12px; }
  .exit { margin-top: auto; display: flex; gap: 8px; flex-wrap: wrap; align-items: center; justify-content: flex-end; }
  .exit p { width: 100%; text-align: right; }
  .quit { display: flex; padding: 8px 10px; gap: 6px; align-items: center; border-radius: 10px; font-size: 13px; color: var(--danger); }
  .quit:hover { background: var(--surface); }
  .update { display:flex; gap:7px; align-items:center; text-align:left; padding:10px 12px;
    background:var(--surface); font-size:13px; font-weight:650; border-radius:11px; }
  .update:hover { background:var(--tint); }
  .update small { text-align:right; color:var(--muted); margin-left:auto; font-size:12px; font-weight:500; }
</style>
