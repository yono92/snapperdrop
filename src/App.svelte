<script lang="ts">
  import { onMount } from 'svelte';
  import logo from '../assets/snapper.svg';
  import CaptureCard from './lib/card/CaptureCard.svelte';
  import Editor from './lib/editor/Editor.svelte';
  import Recent from './lib/recent/Recent.svelte';
  import Icon from './lib/Icon.svelte';
  import { CardSession, initialView } from './lib/state/session';
  import Controls from './lib/desktop/Controls.svelte';
  import UpdatePanel from './lib/update/UpdatePanel.svelte';
  import { emptyUpdateView, UpdateSession } from './lib/update/session';
  import { desktopStatus, onDesktopChange, type DesktopStatus, type Job } from './lib/ipc';

  let view = $state.raw(initialView());
  let desktop = $state.raw<DesktopStatus | null>(null);
  let controls = $state(false);
  let updateOpen = $state(false);
  let update = $state.raw(emptyUpdateView());
  const news = $derived(['available','ready','updated','failed'].includes(update.status?.phase ?? ''));
  const updater = new UpdateSession(value => { update = value; }, showUpdates);
  let confirmation = $state<{ jobId: string; revision: number; photoId?: string; reveal?:boolean }>();
  let editing = $state<{jobId:string; revision:number}>();
  let statusRequest = 0;
  const unavailable = $derived(desktop && [desktop.capture, desktop.recent]
    .some(key => !['active', 'pending'].includes(key.state)));
  const session = new CardSession(state => {
    if (state.busy || state.loading) updater.interruptApproval();
    if (editing && (state.job?.id !== editing.jobId || state.job.revision !== editing.revision)) editing = undefined;
    view = state;
  }, () => {
    closeUpdates();
    controls = false;
    editing = undefined;
    confirmation = undefined;
  });
  const job = $derived(view.job);
  const pending = $derived(job && confirmation?.jobId === job.id && confirmation.revision === job.revision
    ? confirmation : undefined);
  const locked = $derived(view.busy || view.loading);
  let keyboard = false;
  let shell: HTMLElement;

  function menu(open: boolean) {
    closeUpdates();
    controls = false;
    confirmation = undefined;
    session.menu(open);
  }

  function edit(active: Job) {
    if (locked || active.result) return;
    session.edit();
    confirmation = undefined;
    editing = {jobId:active.id,revision:active.revision};
  }

  function confirmRemoval(shown: Job, photoId: string | undefined = undefined) {
    if (photoId && shown.photos.length > 1) {
      void session.remove(shown, photoId);
      return;
    }
    session.fold.cancel();
    confirmation = { jobId: shown.id, revision: shown.revision, photoId };
  }

  function removeConfirmed(shown: Job) {
    const choice = pending;
    confirmation = undefined;
    if (!choice || choice.jobId !== shown.id || choice.revision !== shown.revision) return;
    if (choice.reveal) void session.restore(shown);
    else if (choice.photoId) void session.remove(shown, choice.photoId);
    else void session.forget(shown);
  }

  async function refreshDesktop() {
    const version = ++statusRequest;
    const status = await desktopStatus().catch(() => null);
    if (version === statusRequest) {
      if (status) desktop = status;
      if (status?.updates) await updater.connect();
    }
  }

  function showUpdates() {
    if (view.busy || editing || !desktop?.updates) return;
    confirmation = undefined;
    session.fold.cancel();
    session.menu(false);
    controls = true;
    updateOpen = true;
    updater.dismiss();
    void updater.refresh();
  }

  function closeUpdates() {
    updateOpen = false;
    updater.dismiss();
  }

  function settings() {
    closeUpdates();
    confirmation = undefined;
    session.fold.cancel();
    session.menu(false);
    controls = !controls;
    if (controls) void refreshDesktop();
  }

  function key(event: KeyboardEvent) {
    if (editing || event.defaultPrevented) return;
    if (event.key === 'Escape') {
      if (view.busy) return;
      if (updateOpen && update.confirm) updater.dismiss();
      else if (updateOpen) closeUpdates();
      else if (controls) controls = false;
      else if (confirmation) confirmation = undefined;
      else if (view.menu) menu(false);
      else void session.hide();
      return;
    }
    if (['Control', 'Shift', 'Alt', 'Meta'].includes(event.key)) return;
    keyboard = true;
    session.fold.pause('keyboard', true);
  }

  function pointer() {
    keyboard = false;
    session.fold.pause('keyboard', false);
  }

  function blur() {
    if (confirmation?.reveal) confirmation = undefined;
    if (update.confirm) updater.dismiss();
    pointer();
    session.fold.pause('pointer', false);
  }

  onMount(() => {
    void session.connect();
    let closed = false;
    let off: (() => void) | undefined;
    void onDesktopChange(refreshDesktop).then(stop => {
      if (closed) { stop(); return; }
      off = stop;
      return refreshDesktop();
    }).catch(() => { if (!closed) void refreshDesktop(); });
    const focus = () => {
      if (desktop?.updates) void updater.refresh();
      session.fold.pause('pointer', shell.matches(':hover'));
      if (!view.error) void session.refresh();
    };
    const retry = setInterval(() => {
      if (updateOpen && ['checking','downloading','rechecking'].includes(update.status?.phase ?? '')) {
        void updater.refresh();
      }
      if (view.busy && !view.error && document.visibilityState === 'visible') void session.refresh();
    }, 2000);
    window.addEventListener('focus', focus);
    return () => {
      closed = true;
      ++statusRequest;
      off?.();
      clearInterval(retry);
      updater.dispose();
      window.removeEventListener('focus', focus);
      session.dispose();
    };
  });
</script>

<svelte:window onkeydown={key} onblur={blur} onpointerdown={pointer}
  oncontextmenu={event => event.preventDefault()} />

<main class="shell" bind:this={shell}
  onpointerenter={() => session.fold.pause('pointer', true)}
  onpointerleave={() => session.fold.pause('pointer', false)}
  onpointermove={() => { if (keyboard) pointer(); }}>
  <header>
    <div class="brand">
      <img src={logo} width="34" height="34" alt="" draggable="false" />
      <strong>{editing ? '사진 편집' : 'SnapperDrop'}</strong>
    </div>
    {#if editing}
      <button class="quiet" disabled={locked} onclick={() => editing = undefined}>
        <Icon name="back" size={16} /> 편집 취소
      </button>
    {:else}
    <button class="quiet settings" class:active={controls} class:warn={unavailable || news} disabled={locked}
      aria-label={controls ? '설정 닫기' : '단축키와 실행 설정'} aria-expanded={controls}
      title={news ? '업데이트 소식이 있습니다' : unavailable ? '사용할 수 없는 단축키가 있습니다' : '단축키와 실행 설정'}
      onclick={settings}>
      <Icon name={controls ? 'back' : 'keyboard'} size={19} />
    </button>
    <button class="quiet" class:active={view.menu} disabled={locked || !!view.error}
      aria-expanded={view.menu} onclick={() => menu(!view.menu)}>
      <Icon name={view.menu ? 'back' : 'clock'} size={16} />
      {view.menu ? '돌아가기' : '최근'}
      {#if !view.menu && view.jobs.length}<b>{view.jobs.length}</b>{/if}
    </button>
    <button class="quiet close" title="카드 닫기 (Esc)" aria-label="카드 닫기"
      disabled={view.busy} onclick={() => session.hide()}><Icon name="close" size={19} /></button>
    {/if}
  </header>

  {#if controls && updateOpen}
    <UpdatePanel view={update} session={updater} busy={locked} back={closeUpdates} />
  {:else if controls}
    <Controls status={desktop} refresh={refreshDesktop} busy={locked} hasJobs={view.jobs.length > 0}
      {update} {showUpdates} />
  {:else if view.error}
    <section class="message" role="alert">
      <Icon name="info" size={32} />
      <p>{view.error}</p>
      <button class="primary" onclick={() => session.connect()}>다시 연결</button>
    </section>
  {:else if view.menu}
    <Recent jobs={view.jobs} current={job?.id} busy={locked} open={id => session.open(id)} />
    <button class="primary" disabled={locked} onclick={() => session.capture()}>
      <Icon name="capture"/> 영역 캡처
    </button>
  {:else if view.loading && !job}
    <section class="message" role="status">사진을 준비하고 있습니다…</section>
  {:else if job && editing}
    {#key job.id + ':' + job.revision}
      <Editor {job} urls={view.urls} busy={locked} cancel={() => editing = undefined}
        apply={draft => session.compose(draft)} />
    {/key}
  {:else if job}
    {@const shown = job}
    <CaptureCard job={shown} urls={view.urls} busy={locked || !!pending} added={view.added}
      send={selection => session.send(selection)}
      copy={id => session.copy(shown, id)} remove={id => confirmRemoval(shown, id)} />
    {#if pending}
      <div class="actions confirm" role="group" aria-label={pending.reveal ? '원본 다시 보기 확인' :
          pending.photoId ? '마지막 사진 빼기 확인' : '기록에서 지우기 확인'}>
        <span>{pending.reveal ? '가린 내용이 다시 보입니다.' : pending.photoId ? '마지막 사진을 뺄까요?' :
          shown.result ? '결과와 원본을 지울까요?' : shown.photos.length + '장을 지울까요?'}</span>
        <button class="quiet" onclick={() => confirmation = undefined}>취소</button>
        <button class="danger" disabled={locked} onclick={() => removeConfirmed(shown)}>
          {pending.reveal ? '원본 보기' : pending.photoId ? '사진 빼기' : '지우기'}
        </button>
      </div>
    {:else}
      <div class="actions" class:compact={!shown.result}>
        {#if shown.result}
          <button class="primary" disabled={locked}
            onclick={() => confirmation = {jobId:shown.id,revision:shown.revision,reveal:true}}>
            <Icon name="undo" size={17}/> 원본으로
          </button>
        {:else}
          <button class="primary" disabled={locked || shown.photos.length === 5}
            onclick={() => session.capture(shown)}>
            {#if shown.photos.length === 5}5장 가득 참{:else}<Icon name="add" /> 한 장 더{/if}
          </button>
          <button class="secondary edit" disabled={locked} onclick={() => edit(shown)}
            aria-label="사진 편집" title="화살표, 가리기, 여러 장 합치기">
            <Icon name="edit" size={17} /> 편집
          </button>
        {/if}
        <button class="secondary" disabled={locked} onclick={() => session.capture()}>
          <Icon name="capture" /> 새 캡처
        </button>
        <button class="quiet erase" aria-label="기록에서 지우기" title="이 작업을 기록에서 지우기"
          disabled={locked} onclick={() => confirmRemoval(shown)}>
          <Icon name="trash" size={17} />
        </button>
      </div>
    {/if}
  {:else}
    <section class="welcome">
      <div class="mark" aria-hidden="true">
        <svg viewBox="0 0 180 148" fill="none" stroke="currentColor" stroke-width="3.5" stroke-linecap="round">
          <path d="M27 16h-8q-6 0-6 6v8m140-14h8q6 0 6 6v8M13 118v8q0 6 6 6h8m140-14v8q0 6-6 6h-8"/>
          <path d="M135 11v14m-7-7h14" stroke="#f6a15c"/>
          <path d="M27 29v9m-4.5-4.5h9" stroke="var(--ring)"/>
        </svg>
        <img src={logo} width="128" height="128" draggable="false" alt="" />
      </div>
      <h1>찍고, 끌어다 놓으면 끝.</h1>
      <p>원하는 영역을 찍은 뒤 사진을 폴더나<br/>파일 첨부 칸으로 끌어 놓으세요.</p>
      <button class="primary hero" disabled={locked} onclick={() => session.capture()}>
        <Icon name="capture" size={21} /> 영역 캡처
        {#if desktop?.capture.state === 'active' && desktop.capture.label}
          <kbd>{desktop.capture.label}</kbd>
        {/if}
      </button>
    </section>
  {/if}

  <footer aria-live="polite">
    {#if controls && updateOpen}
      <Icon name="info" size={16} /> 사진과 파일 경로는 업데이트 요청에 포함되지 않습니다.
    {:else if controls}
      <Icon name="info" size={16} /> 닫기는 카드를 숨기고 종료는 최근 기록을 지웁니다.
    {:else if view.dragging}
      <Icon name="cursor" size={16} /> 받을 곳에 놓거나 Esc로 취소하세요.
    {:else if view.notice}
      <Icon name="info" size={16} /> {view.notice}
    {:else if editing}
      <Icon name="cursor" size={16} /> 끌거나 두 점을 선택하세요. 방향키와 Enter도 돼요.
    {:else if job?.result && !view.menu}
      <Icon name="info" size={16} /> 결과만 전달됩니다. 원본은 이 기록에 보관 중입니다.
    {:else if !job && unavailable}
      <Icon name="keyboard" size={16} /> 키보드 버튼에서 단축키 등록 상태를 확인하세요.
    {:else if view.menu || !job}
      <Icon name="clock" size={16} /> 사진은 이 기기에서만 10분간 다시 열 수 있어요.
    {:else}
      <Icon name="cursor" size={16} /> 사진을 끌면 한 장의 PNG 파일로 전달돼요.
    {/if}
  </footer>
</main>

<style>
  .shell {
    --bg: #fbfcf7; --ink: #123a35; --muted: #526b64; --surface: #eaf1e9;
    --panel: #fff; --line: #dce7dc; --ring: #268065; --tint: #e5f7dc;
    --accent: #c1f57c; --danger: #ae392b; --primary: #105749; --on-primary: #fff;
    --primary-hover: #0c453b;
    background: var(--bg); color: var(--ink); color-scheme: light dark;
    font: 14px/1.5 "Segoe UI", "Malgun Gothic", "Apple SD Gothic Neo", sans-serif;
    -webkit-font-smoothing: antialiased; text-rendering: optimizeLegibility;
    word-break: keep-all; user-select: none; -webkit-user-select: none;
    display: flex; flex-direction: column; gap: 13px; height: 100dvh; min-height: 360px;
    padding: 12px 18px 14px; overflow: auto;
  }
  @media(prefers-color-scheme: dark) {
    .shell {
      --bg: #122522; --surface: #243c36; --panel: #182f2a; --line: #314a42;
      --ink: #f4faed; --muted: #b4c9c0; --ring: #8be2a4; --tint: #234638;
      --danger: #ffafa6; --primary: #a6e8c6; --on-primary: #083a33; --primary-hover: #b7f4d4;
    }
  }
  .shell, .shell :global(*) { box-sizing: border-box; }
  :global(:where(.shell button)) {
    font: inherit; color: inherit; background: none; border: 0; cursor: pointer; padding: 0;
    -webkit-tap-highlight-color: transparent;
  }
  .shell :global(button:focus-visible) { outline: 2px solid var(--ring); outline-offset: 2px; }
  :global(:where(.shell button:disabled)) { cursor: default; }
  .shell :global(svg) { flex: none; pointer-events: none; }
  .shell > :global(section), .shell > :global(.card) { flex: 1; }
  header, .brand, .quiet, .primary, .secondary, .actions, footer {
    display: flex; align-items: center; gap: 7px;
  }
  header, .actions, footer { flex: none; }
  .brand { margin-right: auto; gap: 6px; }
  .brand strong { font-weight: 750; font-size: 19px; letter-spacing: -.8px; }
  .quiet, .secondary, .primary, .danger {
    border-radius: 11px; padding: 0 12px; height: 40px; justify-content: center;
    font-weight: 650; white-space: nowrap;
  }
  .quiet { height: 32px; padding: 0 9px; font-size: 13px; color: var(--muted); gap: 5px; }
  .quiet:hover, .quiet.active, .secondary { color: var(--ink); background: var(--surface); }
  .close, .settings { padding: 0; width: 32px; }
  .settings { position: relative; }
  .warn::after {
    content: ""; position: absolute; width: 7px; height: 7px; border-radius: 50%; top: 3px;
    right: 3px; background: #f79542; box-shadow: 0 0 0 2px var(--bg);
  }
  .erase { width: 38px; height: 40px; }
  .erase:hover { color: var(--danger); }
  b { font-size: 11px; background: var(--surface); color: var(--ink); border-radius: 6px; padding: 1px 5px; }
  .actions .primary, .actions .secondary { flex: 1; }
  .actions .edit { flex:none; }
  .compact { gap:5px; }
  .compact > button { padding:0 7px; gap:5px; font-size:14px; }
  .compact .erase { padding:0; width:32px; }
  .confirm { font-size:13px; }
  .confirm button { padding:0 9px; }
  .primary { color: var(--on-primary); background: var(--primary); }
  .primary:enabled:hover { background: var(--primary-hover); }
  .primary:disabled, .secondary:disabled { opacity: .68; }
  .secondary:enabled:hover { box-shadow: inset 0 0 0 1px var(--ring); }
  .danger { color: white; background: #aa372c; }
  .confirm span { flex: 1; font-weight: 600; }
  .message, .welcome {
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    text-align: center; gap: 13px;
  }
  .mark {
    display: grid; place-items: center; width: 182px; height: clamp(96px, 29vh, 150px);
    position: relative; color: var(--ring);
    background: radial-gradient(ellipse at center, var(--tint) 25%, transparent 72%);
  }
  .mark img { width: auto; height: 86%; position: absolute; }
  .mark svg { height: 100%; }
  h1 { font-size: clamp(21px, 5.8vw, 26px); font-weight: 760; letter-spacing: -1px; margin: 0; }
  p { margin: 0; color: var(--muted); font-size: 14px; line-height: 1.65; }
  .hero { height: 48px; width: min(100%, 282px); margin-top: 10px; border-radius: 14px; font-size: 16px; }
  kbd {
    font: 500 12px/1.5 "Segoe UI", sans-serif; border: 1px solid currentColor; border-radius: 5px;
    padding: 1px 5px; margin-left: 7px; opacity: .85; max-width: 126px;
    text-overflow: ellipsis; overflow: hidden; white-space: nowrap;
  }
  footer { border-top: 1px solid var(--line); color: var(--muted); padding-top: 11px; font-size: 12px; }
  @media(max-height: 450px), (max-width: 359px) {
    .shell { padding: 9px 12px 11px; gap: 9px; }
    .welcome { gap: 8px; }
    .hero { height: 42px; margin-top: 4px; }
    header { gap: 2px; }
    .compact > button { padding:0 5px; font-size:13px; gap:4px; }
    footer { font-size: 11px; padding-top: 8px; }
  }
</style>
