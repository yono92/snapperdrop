<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../Icon.svelte';
  import type { Draft, Job, Layout, Mark } from '../ipc';
  import {
    arrowColor, arrowPoints, clamp, layoutPlan, markFor, markLimit, maskColor, project,
    request, steps, type History, type Point,
  } from './geometry';

  let { job, urls, busy, apply, cancel }: {
    job:Job; urls:string[]; busy:boolean;
    apply:(draft:Draft) => Promise<void>; cancel:() => void;
  } = $props();

  let layout = $state<Layout>('single');
  let index = $state(0);
  let tool = $state<Mark['kind']>('arrow');
  let history = $state.raw<History>({done:[],undone:[]});
  let origin = $state.raw<Point | null>(null);
  let cursor = $state.raw<Point | null>(null);
  let pointerId:number | undefined;
  let second = false;
  let warning = $state('');
  let next = $state<{mode:Layout; index:number}>();
  let zoom = $state(1);
  let viewport:HTMLDivElement;
  let surface = $state<HTMLButtonElement>();
  const frame = $derived(layoutPlan(job.photos, layout,index));
  const sketch = $derived(origin && cursor ? markFor(tool,origin,cursor) : null);
  const marks = $derived(sketch ? [...history.done,sketch] : history.done);
  const count = $derived(history.done.length);
  const canApply = $derived(!busy && frame && !origin && !next && (layout !== 'single' || count > 0));
  const label = $derived(tool === 'arrow' ? '화살표' : '가리기');

  function stop() {
    pointerId = undefined;
    second = false;
    cursor = origin = null;
    warning = '';
  }
  function switchTo(mode:Layout, selected:number, confirmed = false) {
    if (busy || layout === mode && index === selected) return;
    stop();
    if (count && !confirmed) {
      next = {mode,index:selected};
      return;
    }
    next = undefined;
    history = {done:[],undone:[]};
    layout = mode;
    index = selected;
    zoom = 1;
    if (viewport) { viewport.scrollTop = 0; viewport.scrollLeft = 0; }
  }
  function choose(value:Mark['kind']) {
    stop();
    tool = value;
    surface?.focus({preventScroll:true});
  }
  function add(end:Point) {
    const mark = origin && markFor(tool,origin,end);
    stop();
    if (!mark) { warning = '조금 더 넓게 표시하세요.'; return; }
    const updated = steps(history,mark);
    if (updated === history) warning = '표시 한도에 도달했습니다. 하나를 취소하세요.';
    history = updated;
  }
  function undo(action:'undo'|'redo') {
    stop();
    history = steps(history, action);
  }
  function point(e:PointerEvent, bound:boolean) {
    return frame && surface && project(surface.getBoundingClientRect(),frame,e.clientX,e.clientY,bound);
  }
  function start(e:PointerEvent) {
    if (busy || next || pointerId !== undefined || e.button !== 0 || !e.isPrimary) return;
    const p = point(e,false);
    if (!p || !surface) return;
    e.preventDefault();
    surface.focus({preventScroll:true});
    try { surface.setPointerCapture(e.pointerId); } catch { stop(); return; }
    pointerId = e.pointerId;
    second = !!origin;
    origin ??= p;
    cursor = p;
    warning = '';
  }
  function move(e:PointerEvent) {
    if (!origin || e.pointerId !== pointerId && (pointerId !== undefined || !e.isPrimary)) return;
    cursor = point(e,true) ?? null;
  }
  function finish(e:PointerEvent) {
    if (e.pointerId !== pointerId || !origin) return;
    const end = point(e,true);
    pointerId = undefined;
    if (!end || busy) { stop(); return; }
    if (!second && !markFor(tool,origin,end)) { cursor = origin; return; }
    add(end);
  }
  function interrupted(e:PointerEvent) {
    if (e.pointerId === pointerId) stop();
  }
  function key(e:KeyboardEvent) {
    if (busy || e.defaultPrevented) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      if (next) next = undefined;
      else if (origin) stop();
      else cancel();
      return;
    }
    if (next || e.altKey) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      undo(e.shiftKey ? 'redo' : 'undo');
    }
  }
  function aim(e:KeyboardEvent) {
    if (!frame || pointerId !== undefined || busy || next || e.ctrlKey || e.metaKey || e.altKey) return;
    const current = cursor ?? {x:Math.floor(frame.width/2),y:Math.floor(frame.height/2)};
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      if (e.repeat) return;
      if (origin) add(current);
      else { origin = current; cursor = current; warning = ''; }
      return;
    }
    const delta:Record<string,Point> = {
      ArrowLeft:{x:-1,y:0}, ArrowRight:{x:1,y:0}, ArrowUp:{x:0,y:-1}, ArrowDown:{x:0,y:1},
    };
    if (!Object.hasOwn(delta,e.key)) return;
    e.preventDefault();
    const step = e.shiftKey ? 1 : Math.max(1,Math.round(Math.min(frame.width,frame.height)/40));
    cursor = {x:clamp(current.x+delta[e.key].x*step,frame.width),
      y:clamp(current.y+delta[e.key].y*step,frame.height)};
    if (zoom > 1) void tick().then(() => surface?.querySelector('.cross')?.scrollIntoView?.({block:'nearest',inline:'nearest'}));
  }
  async function magnify() {
    stop();
    zoom = zoom === 4 ? 1 : zoom*2;
    await tick();
    viewport.scrollLeft = (viewport.scrollWidth-viewport.clientWidth)/2;
    viewport.scrollTop = (viewport.scrollHeight-viewport.clientHeight)/2;
  }
  function submit() {
    if (frame && canApply) void apply(request(job,frame,history.done));
  }
</script>

<svelte:window onblur={stop} onkeydown={key} />

<section class="studio" aria-label="사진 편집 도구">
  {#if job.photos.length > 1}
    <div class="layouts" role="group" aria-label="사용할 사진과 합치기 방향">
      <div class="picks">
        {#each job.photos as photo, i (photo.id)}
          <button class="pick" disabled={busy || !!next} aria-label={(i+1)+'번 사진만 편집'}
            aria-pressed={layout === 'single' && index === i} onclick={() => switchTo('single',i)}>
            <img alt="" src={urls[i]} draggable="false"/><span>{i+1}</span>
          </button>
        {/each}
      </div>
      <button disabled={busy || !!next} aria-label="세로 합치기" aria-pressed={layout==='vertical'}
        onclick={() => switchTo('vertical',0)}><Icon name="vertical" size={15} /> 세로</button>
      <button disabled={busy || !!next} aria-label="가로 합치기" aria-pressed={layout==='horizontal'}
        onclick={() => switchTo('horizontal',0)}><Icon name="horizontal" size={15} /> 가로</button>
    </div>
  {/if}
  <div class="viewport" bind:this={viewport}>
    {#if frame}
      {@const size = frame}
      <button class="surface" bind:this={surface} style:width={zoom*100+'%'} style:height={zoom*100+'%'}
        disabled={busy || !!next} aria-label={label+' 위치 선택'} aria-describedby="position-help"
        onpointerdown={start} onpointermove={move} onpointerup={finish}
        onpointercancel={interrupted} onlostpointercapture={interrupted} onkeydown={aim}>
        <svg viewBox={'0 0 '+size.width+' '+size.height} preserveAspectRatio="xMidYMid meet" aria-hidden="true">
          <rect width={size.width} height={size.height} fill="white"/>
          {#each size.parts as part (part.photo.id)}
            <image href={urls[part.index]} x={part.x} y={part.y} width={part.photo.widthPx}
              height={part.photo.heightPx} preserveAspectRatio="none"/>
          {/each}
          {#each marks.filter(m=>m.kind==='arrow') as item}
            <polygon points={arrowPoints(item,size).map(p=>p.x+','+p.y).join(' ')} fill={arrowColor}/>
          {/each}
          {#each marks.filter(m=>m.kind==='mask') as item}
            <rect x={item.x1} y={item.y1} width={item.x2-item.x1} height={item.y2-item.y1} fill={maskColor}/>
          {/each}
          {#if cursor}
            {@const r = Math.max(size.width,size.height)/44/zoom}
            <circle class="cross" cx={cursor.x} cy={cursor.y} r={r} fill="none"
              stroke="white" stroke-width={r/2}/>
            <circle cx={cursor.x} cy={cursor.y} r={r} fill="none" stroke="#105749" stroke-width={r/4}/>
          {/if}
        </svg>
      </button>
    {:else}
      <p role="alert">결과가 너무 큽니다.<br/>사진 한 장이나 다른 배치를 선택하세요.</p>
    {/if}
  </div>

  {#if next}
    {@const choice = next}
    <div class="confirm" role="group" aria-label="편집 대상 변경 확인">
      <span>그린 표시를 지울까요?</span>
      <button onclick={() => next=undefined}>취소</button>
      <button class="apply" onclick={() => switchTo(choice.mode,choice.index,true)}>바꾸기</button>
    </div>
  {:else}
    <div class="tools" role="group" aria-label="표시 방법">
      <button disabled={busy} aria-pressed={tool==='arrow'} onclick={() => choose('arrow')}>
        <Icon name="pointer" size={15}/> 화살표
      </button>
      <button disabled={busy} aria-pressed={tool==='mask'} onclick={() => choose('mask')}>
        <Icon name="mask" size={16}/> 가리기
      </button>
      <span></span>
      <button aria-label="실행 취소" title="실행 취소 (Ctrl+Z)"
        disabled={!count || busy} onclick={() => undo('undo')}><Icon name="undo"/></button>
      <button aria-label="다시 실행" title="다시 실행 (Ctrl+Shift+Z)"
        disabled={!history.undone.length || busy} onclick={() => undo('redo')}><Icon name="redo"/></button>
      <button aria-label="배율 변경" title="1배, 2배, 4배 확대" disabled={busy || !frame} onclick={magnify}>
        {#if zoom===1}<Icon name="zoom"/>{:else}{zoom}×{/if}
      </button>
    </div>
    <div class="bottom">
      <div id="position-help" aria-live="polite">
        {#if warning}<span class="warning">{warning}</span>
        {:else if frame}
          <b>{frame.width} × {frame.height} px</b>
          <small>{origin ? '끝점 선택 · Esc로 취소' : (layout==='single' ? '사진 '+(index+1) : job.photos.length+'장 합치기')+' · 표시 '+count+'/'+markLimit}</small>
        {/if}
      </div>
      <button class="apply" disabled={!canApply} onclick={submit}>
        {#if busy}만드는 중…{:else}<Icon name="check" size={17} /> 결과 만들기{/if}
      </button>
    </div>
  {/if}
</section>

<style>
  .studio { display:flex; flex-direction:column; gap:9px; min-height:0; }
  .layouts,.tools,.bottom,.picks,.confirm,button { display:flex; align-items:center; gap:5px; }
  .layouts,.tools,.bottom,.confirm { flex:none; }
  .picks,.tools span,.confirm span { flex:1; min-width:0; }
  .confirm,.warning { font-size:12px; }
  button { justify-content:center; height:33px; min-width:32px; padding:0 8px; border-radius:9px;
    font-size:13px; font-weight:650; white-space:nowrap; color:var(--ink); }
  button:not(.surface):enabled:hover { background:var(--surface); }
  button[aria-pressed=true],button[aria-pressed=true]:enabled:hover { background:var(--tint); color:var(--primary); }
  .pick { position:relative; border-radius:7px; width:36px; height:30px; min-width:0; padding:0; }
  .pick[aria-pressed=true] { outline:2px solid var(--ring); outline-offset:1px; }
  .pick img { width:100%; height:100%; border-radius:7px; object-fit:cover; }
  .pick span { position:absolute; bottom:0; right:0; font:650 11px/16px system-ui;
    color:white; background:#112722e6; border-radius:4px; width:16px; }
  .viewport { flex:1; min-height:110px; overflow:auto; background:var(--surface); border-radius:13px;
    border:1px solid var(--line); position:relative; scrollbar-width:thin; }
  .surface { display:block; padding:0; min-width:0; cursor:crosshair;
    touch-action:none; user-select:none; -webkit-user-select:none; }
  .surface:focus-visible { outline-offset:-3px; }
  .surface svg { display:block; width:100%; height:100%; }
  .viewport p { text-align:center; font-size:13px; line-height:1.65; padding-top:20px; }
  .tools button { color:var(--muted); }
  .bottom { justify-content:space-between; min-height:40px; gap:10px; }
  .bottom b { display:block; font-size:13px; font-weight:650; }
  small { font-size:11px; color:var(--muted); }
  .apply { height:39px; padding:0 14px; color:var(--on-primary); background:var(--primary); }
  button.apply:enabled:hover { background:var(--primary-hover); }
  button:disabled:not(.surface) { opacity:.46; }
  .warning { color:var(--danger); }
  @media(max-width:359px) {
    .layouts,.tools { gap:3px; }
    .tools button,.layouts button:not(.pick) { padding:0 6px; font-size:12px; }
    .tools button { min-width:29px; }
  }
</style>
