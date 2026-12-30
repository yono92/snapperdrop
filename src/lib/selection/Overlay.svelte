<script lang="ts">
  import { finishRegion } from '../ipc';
  import { selectionSpace, pixelLength, rectangle, type Display, type Region, type Point } from './region';

  let { requestId }: { requestId: number } = $props();
  let surface: HTMLDivElement;
  let origin: Point = [0, 0];
  let pointer = $state<number>();
  let rect = $state<Region | null>(null);
  let sent = $state(false);
  let failure = $state(false);

  const display = (window as Window & { __SNAPPER_DISPLAY__?: Display }).__SNAPPER_DISPLAY__;
  let dpr = window.devicePixelRatio;
  let space = selectionSpace(dpr, [0, 0], display);
  const point = (event: PointerEvent) => space.point([event.clientX, event.clientY]);
  function update(event: PointerEvent) {
    if (event.pointerId !== pointer || sent) return;
    if (window.devicePixelRatio !== dpr) { void submit(null); return; }
    rect = rectangle(origin, point(event), space.viewport);
  }

  function start(event: PointerEvent) {
    if (sent || !event.isPrimary || pointer !== undefined) return;
    if (event.button === 2) { void submit(null); return; }
    if (event.button !== 0) return;
    event.preventDefault();
    try { surface.setPointerCapture(event.pointerId); }
    catch { void submit(null); return; }
    dpr = window.devicePixelRatio;
    space = selectionSpace(dpr, [surface.clientWidth, surface.clientHeight], display);
    pointer = event.pointerId;
    origin = point(event);
    rect = null;
  }

  function end(event: PointerEvent) {
    if (event.pointerId !== pointer || event.button !== 0 || sent) return;
    update(event);
    if (!sent) void submit(space.logical(rect));
  }

  function cancel(event: PointerEvent) {
    if (pointer === event.pointerId) void submit(null);
  }

  async function submit(result: Region | null) {
    if (sent) return;
    sent = true;
    pointer = undefined;
    rect = null;
    try {
      await finishRegion(requestId, result);
    } catch {
      failure = true;
      sent = false;
    }
  }

  function key(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      void submit(null);
    }
  }

  function pixels(a: number, b: number) {
    return pixelLength(a, b, space.ratio);
  }
</script>

<svelte:window onkeydown={key} onpointerdown={start} onpointermove={update} onpointerup={end}
  onpointercancel={cancel} onlostpointercapture={cancel}
  onblur={() => { if (pointer !== undefined) void submit(null); }}
  oncontextmenu={e => e.preventDefault()} />

<div bind:this={surface} class="surface" class:dimming={!rect && !sent}>
  {#if rect}
    <div class="box" style:left={Math.min(rect.x1, rect.x2) + 'px'}
      style:top={Math.min(rect.y1, rect.y2) + 'px'}
      style:width={Math.abs(rect.x2 - rect.x1) + 'px'}
      style:height={Math.abs(rect.y2 - rect.y1) + 'px'}></div>
  {/if}
  {#if !sent}
    <div class="guide" role="status">
      {#if failure}
        연결하지 못했습니다. Esc로 닫아 주세요.
      {:else if rect}
        <b>{pixels(rect.x1, rect.x2)} × {pixels(rect.y1, rect.y2)} px</b>
      {:else}
        찍을 영역을 드래그하세요
      {/if}
      <span><kbd>Esc</kbd> 취소</span>
    </div>
  {/if}
</div>

<style>
  .surface {
    position: fixed; inset: 0; overflow: hidden; cursor: crosshair; user-select: none;
    touch-action: none; color: #fff; font: 14px/1.4 "Segoe UI", "Malgun Gothic", sans-serif;
  }
  .dimming { background: rgb(5 25 25 / 30%); }
  .box {
    position: absolute; outline: 2px solid #b8f569;
    box-shadow: 0 0 0 2px #194b46, 0 0 0 200vmax rgb(5 25 25 / 40%);
  }
  .guide {
    position: absolute; top: 24px; left: 50%; transform: translateX(-50%); display: flex;
    gap: 16px; align-items: center; border-radius: 14px; padding: 12px 18px;
    pointer-events: none; background: #102f30; box-shadow: 0 2px 10px #001b1833;
    font-weight: 600; white-space: nowrap; font-variant-numeric: tabular-nums;
  }
  .guide span { color: #d0e5e0; font-size: 12px; }
  kbd { margin-right: 3px; padding: 2px 5px; border: 1px solid #88a7a1; border-radius: 5px; }
  b { color: #d6ff96; }
</style>
