<script lang="ts">
  import { scale } from 'svelte/transition';
  import { dragSource, select } from './selection';
  import type { Job, Selection } from '../ipc';
  import BundleHandle from './BundleHandle.svelte';
  import Icon from '../Icon.svelte';

  let { job, urls, busy, added, send, copy, remove }: {
    job: Job; urls: string[]; busy: boolean; added?: string;
    send: (request: Selection) => void;
    copy: (id: string) => void; remove: (id: string) => void;
  } = $props();
  const count = $derived(job.photos.length);
  const animate = (id: string) => id === added && !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
</script>

<div class="card" class:multi={count > 1}>
  <div class="grid" data-items={count}>
    {#each job.photos as photo, index (photo.id)}
      {@const number = String(index + 1).padStart(2, '0')}
      {@const dimensions = photo.widthPx + ' × ' + photo.heightPx}
      <figure in:scale={{ start: .94, opacity: .6, duration: animate(photo.id) ? 145 : 0 }}>
        <button class="photo" disabled={busy} use:dragSource={() => send(select(job, photo.id))}
          aria-label={number + '번 사진만 끌기, ' + dimensions + ' PNG'}
          title={number + '번 사진 · ' + dimensions + ' px · 이 사진만 끌기'}>
          <img src={urls[index]} alt="" draggable="false" />
        </button>
        <figcaption>
          {#if count === 1}
            <span class="format">{job.result === 'combined' ? '합친 PNG' : job.result ? '편집 PNG' : 'PNG'}</span>
            <span class="dimensions">{dimensions} px</span>
          {:else}
            <span class="number">{number}</span>
          {/if}
          <button class="tool copy" disabled={busy} onclick={() => copy(photo.id)}
            aria-label={number + '번 사진 복사'} title={number + '번 사진 원본 크기로 복사'}>
            <Icon name="copy" size={15} /><span>복사</span>
          </button>
          {#if !job.result}
            <button class="tool remove" disabled={busy} onclick={() => remove(photo.id)}
              aria-label={number + '번 사진 빼기'} title={number + '번 사진 빼기'}>
              <Icon name="remove" size={16} /><span>빼기</span>
            </button>
          {/if}
        </figcaption>
      </figure>
    {/each}
  </div>
  {#if count >= 2}
    <BundleHandle {count} {busy} start={() => send(select(job))} />
  {/if}
</div>

<style>
  .card { display: grid; min-height: 0; grid-template-rows: minmax(0, 1fr); gap: 10px; }
  .multi { grid-template-rows: minmax(0, 1fr) auto; }
  .grid {
    display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); grid-auto-rows: minmax(0, 1fr);
    gap: 9px 10px; min-height: 0;
  }
  figure {
    display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 4px; margin: 0;
    min-width: 0; min-height: 0; grid-column: span 3; container-type: inline-size;
  }
  [data-items="1"] figure, [data-items="3"] figure:first-child { grid-column: span 6; }
  [data-items="5"] figure:nth-child(-n+3) { grid-column: span 2; }
  .photo {
    width: 100%; height: 100%; display: block; border-radius: 11px; cursor: grab;
    overflow: hidden; background: var(--surface); touch-action: none;
    box-shadow: inset 0 0 0 1px var(--line); min-height: 0;
  }
  [data-items="1"] .photo { border-radius: 15px; }
  .photo:hover, .card:has(:global(.bundle:is(:hover, :focus-visible))) .photo {
    outline: 2px solid var(--ring); outline-offset: 1px;
  }
  .photo:active, .photo:disabled { cursor: grabbing; }
  img { display: block; width: 100%; height: 100%; object-fit: contain; pointer-events: none; }
  figcaption { display: flex; gap: 4px; align-items: center; min-height: 26px; }
  .number, .dimensions { color: var(--muted); font-size: 12px; font-variant-numeric: tabular-nums; }
  .number { font-weight: 700; padding-left: 2px; }
  .format {
    color: var(--muted); font-size: 10px; font-weight: 700; letter-spacing: .25px;
    background: var(--surface); border-radius: 6px; padding: 3px 6px; margin-right: 3px;
  }
  .copy { margin-left: auto; }
  .remove { color: var(--muted); }
  .remove:hover { color: var(--danger); }
  .tool {
    min-width: 26px; height: 27px; border-radius: 7px; padding: 0 5px; font-size: 12px;
    display: flex; gap: 4px; align-items: center; justify-content: center; font-weight: 600;
  }
  [data-items="1"] .copy { font-size: 13px; padding: 0 11px; height: 32px; }
  .tool:hover { background: var(--surface); }
  @container (max-width: 141px) { .remove span { display: none; } }
  @container (max-width: 111px) { .copy span { display: none; } figcaption { gap: 1px; } }
</style>
