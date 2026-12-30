<script lang="ts">
  import { dragSource } from './selection';
  let { count, busy, start }: { count: number; busy: boolean; start: () => void } = $props();
</script>

<button class="bundle" use:dragSource={start} disabled={busy}
  aria-label={count + '장 모두 끌기'} title="이 손잡이를 끌면 모든 사진이 PNG 파일로 전달됩니다">
  <svg viewBox="0 0 44 36" width="35" height="29" aria-hidden="true">
    <path d="M2 25Q4 4 22 4t20 21C35 34 9 34 2 25Z" fill="#155852" stroke="#103e38" stroke-width="2.5"/>
    <path d="m22 8 11 7-4 12H15l-4-12zM22 4v4M6 12l5 3m22 0 5-3M15 27l-4 3m18-3 4 3" stroke="#79cc98" stroke-width="1.6" fill="none"/>
    <text x="22" y="23" font-size="14" font-weight="bold" text-anchor="middle" fill="white">{count}</text>
  </svg>
  {count}장 모두 끌기
  <svg viewBox="0 0 20 20" width="18" height="18" fill="currentColor" aria-hidden="true">
    {#each [4, 10, 16] as y}
      <circle cx="7" cy={y} r="1.6"/><circle cx="13" cy={y} r="1.6"/>
    {/each}
  </svg>
</button>

<style>
  .bundle {
    background: var(--accent); color: #123d34; display: flex; align-items: center;
    justify-content: center; gap: 10px; font-size: 15px; font-weight: 720; padding: 7px;
    border-radius: 13px; cursor: grab; touch-action: none;
  }
  .bundle:hover { background: #b5ef6b; box-shadow: inset 0 0 0 1px #73b730; }
  .bundle:active, .bundle:disabled { cursor: grabbing; }
  svg { pointer-events: none; }
</style>
