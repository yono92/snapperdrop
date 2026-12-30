<script lang="ts">
  import Icon from '../Icon.svelte';
  import { faultText, title, restartWarning, progressText, type UpdateSession, type UpdateView } from './session';

  let { view, session, busy, back }: {
    view: UpdateView; session: UpdateSession; busy: boolean; back: () => void;
  } = $props();
  const s = $derived(view.status);
  const waiting = $derived(view.pending || s?.phase === 'installing' || s?.phase === 'rechecking');
  const confirm = $derived(s?.phase === 'ready' && !!view.confirm && view.confirm === s.attemptId);
  const problem = $derived(view.issue || (s?.error ? faultText(s.error) : ''));
  const frozen = $derived(s?.phase === 'rechecking' || s?.phase === 'installing');

  async function defer() {
    if (await session.defer()) back();
  }
</script>

<section aria-label="SnapperDrop 업데이트">
  <div class="toolbar">
    <button type="button" class="back" onclick={back}><Icon name="back" size={16}/> 실행 설정</button>
    {#if s}<span>현재 버전 <b>{s.currentVersion}</b></span>{/if}
  </div>
  {#if s}
    <div class="heading" aria-live="polite">
      <span class="mark" class:error={s.phase === 'failed'}>
        <Icon name={s.phase === 'failed' ? 'info' : s.phase === 'updated' || s.phase === 'current' ?
          'check' : 'download'} size={22}/>
      </span>
      <div>
        <h2>{confirm ? '설치 후 다시 시작할까요?' : title(s)}</h2>
        {#if s.nextVersion}<strong>SnapperDrop {s.nextVersion}</strong>{/if}
      </div>
    </div>
    {#if confirm}
      <p class="notice" role="alert">{restartWarning}</p>
    {:else if s.notes}
      <div class="notes"><b>변경 내용</b><p>{s.notes}</p></div>
    {:else if s.phase === 'idle'}
      <p>새 버전과 변경 내용을 확인합니다. 설치 파일은 다운로드를 선택한 뒤에 받습니다.</p>
    {:else if s.phase === 'updated'}
      <p>새 버전을 열었습니다. 단축키와 캡처 기능을 확인해 보세요.</p>
    {/if}

    {#if s.phase === 'downloading'}
      <div class="meter">
        {#if s.totalBytes}
          <progress aria-label="설치 파일 다운로드" value={s.receivedBytes} max={s.totalBytes}></progress>
        {:else}
          <progress aria-label="설치 파일 다운로드"></progress>
        {/if}
        <span>{progressText(s)}</span>
      </div>
    {:else if s.phase === 'checking' || frozen}
      <progress aria-label={title(s)}></progress>
    {/if}
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    {#if s.phase === 'ready' && busy}<p role="status">작업을 마친 뒤 다시 승인하세요.</p>{/if}
    <div class="actions">
      {#if s.phase === 'available'}
        <button disabled={waiting} onclick={defer}>나중에</button>
        <button class="action" disabled={waiting} onclick={() => session.download()}>
          <Icon name="download" size={16}/> 다운로드
        </button>
      {:else if s.phase === 'downloading'}
        <button disabled={waiting} onclick={() => session.cancel()}>다운로드 취소</button>
      {:else if s.phase === 'ready'}
        <button disabled={waiting} onclick={defer}>나중에</button>
        {#if confirm}
          <button class="action" disabled={waiting || busy} onclick={() => session.approve(busy)}>
            설치하고 다시 시작
          </button>
        {:else}
          <button class="action" disabled={waiting || busy} onclick={() => session.ask()}>설치 검토</button>
        {/if}
      {:else if s.phase !== 'checking' && !frozen}
        <button class="action" disabled={waiting} onclick={() => session.check()}>
          {s.phase === 'idle' ? '업데이트 확인' : '다시 확인'}
        </button>
      {/if}
    </div>
    {#if !confirm}
      <div class="preference">
        <div>
          <b>자동으로 새 버전 확인</b>
          <p>켤 때 한 번, 이후 24시간마다 확인합니다.<br/>다운로드와 설치는 직접 선택합니다.</p>
        </div>
        <button role="switch" aria-label="자동으로 새 버전 확인" aria-checked={s.enabled}
          class="switch" disabled={waiting} onclick={() => session.enable(!s.enabled)}>
          <span></span>
        </button>
      </div>
    {/if}
  {:else if problem}
    <p role="alert">{problem}</p>
    <button class="action" onclick={() => { void session.connect(); void session.refresh(); }}>다시 확인</button>
  {:else}
    <p role="status">업데이트 설정을 불러오는 중입니다.</p>
  {/if}
</section>

<style>
  section { min-height:0; padding:3px; display:flex; flex-direction:column; gap:12px; overflow:auto; }
  section > * { flex:none; }
  .toolbar,.heading,.preference,.actions,button { display:flex; align-items:center; gap:9px; }
  .toolbar,.preference { justify-content:space-between; }
  .toolbar { font-size:12px; color:var(--muted); }
  .back { padding:5px 3px; font-size:13px; gap:4px; color:var(--ink); font-weight:600; }
  .back:hover { text-decoration:underline; text-underline-offset:3px; }
  h2 { margin:0; font-size:18px; line-height:1.3; letter-spacing:-.5px; }
  .heading strong { display:block; color:var(--muted); font-size:12px; margin-top:3px; }
  .mark { display:grid; place-items:center; flex:none; width:42px; height:42px;
    background:var(--tint); color:var(--primary); border-radius:14px; }
  .error,.problem { color:var(--danger); }
  p { margin:0; color:var(--muted); font-size:13px; overflow-wrap:anywhere; }
  .notes,.notice { border-radius:12px; padding:10px 13px; background:var(--surface); font-size:13px; }
  .notice { color:var(--ink); border-left:3px solid var(--ring); }
  .notes { max-height:120px; overflow:auto; user-select:text; -webkit-user-select:text; }
  .notes p { margin-top:3px; white-space:pre-wrap; }
  progress { width:100%; accent-color:var(--ring); height:8px; }
  .meter { display:grid; gap:6px; color:var(--muted); font-size:12px; font-variant-numeric:tabular-nums; }
  .actions { flex-wrap:wrap; justify-content:flex-end; }
  .actions button,.action { padding:9px 14px; background:var(--surface); font-weight:650; border-radius:11px;
    justify-content:center; font-size:13px; white-space:nowrap; }
  .actions .action,.action { color:var(--on-primary); background:var(--primary); }
  .action:enabled:hover { background:var(--primary-hover); }
  button:disabled { opacity:.6; }
  .preference { border-top:1px solid var(--line); padding-top:11px; margin-top:auto; font-size:13px; }
  .preference p { margin-top:4px; font-size:12px; }
  .switch { width:43px; height:25px; padding:3px; border-radius:20px; flex:none; background:var(--muted); }
  .switch span { display:block; background:var(--panel); width:19px; height:19px; border-radius:50%; }
  .switch[aria-checked=true] { background:var(--primary); justify-content:flex-end; }
</style>
