<script lang="ts">
  import { onMount } from 'svelte';
  import { readThumbnail, type Job } from '../ipc';
  import Icon from '../Icon.svelte';

  let { jobs, current, busy, open }: {
    jobs: Job[]; current?: string; busy: boolean; open: (jobId: string) => void;
  } = $props();

  const time = new Intl.DateTimeFormat('ko-KR', { hour: 'numeric', minute: '2-digit' });
  let now = $state(Date.now());
  onMount(() => {
    const timer = setInterval(() => now = Date.now(), 5000);
    return () => clearInterval(timer);
  });

  function preview(node: HTMLImageElement, job: Job) {
    let active = true;
    let url: string | undefined;
    readThumbnail(job.id, job.photos[0].id).then(data => {
      if (!active) return;
      url = URL.createObjectURL(new Blob([data], { type: 'image/png' }));
      node.src = url;
    }).catch(() => { if (active) node.hidden = true; });
    return {
      destroy() {
        active = false;
        if (url) URL.revokeObjectURL(url);
      },
    };
  }
</script>

<section aria-label="최근 캡처 목록">
  <div class="intro">
    <h2>최근 캡처</h2>
    <span>10분 동안 최대 5개 보관</span>
  </div>
  {#if jobs.length}
    <ol>
      {#each jobs as job, i (job.id + ':' + job.revision)}
        {@const remaining = Math.max(0, Math.ceil((job.expiresAt - now) / 60000))}
        <li>
          <button disabled={busy} aria-current={job.id === current ? 'true' : undefined}
            onclick={() => open(job.id)}>
            <div class="thumb"><img alt="" draggable="false" use:preview={job} /></div>
            <div class="caption">
              <strong>{job.result === 'combined' ? '합친 사진' : job.result ? '편집 사진' : '사진'} {job.photos.length}장 <span>· {time.format(job.expiresAt - 600000)}</span></strong>
              <small>{remaining ? remaining + '분 남음' : '곧 만료'}</small>
            </div>
            {#if i === 0}<em>최신</em>{/if}
            <Icon name={job.id === current ? 'check' : 'arrow'} size={17} />
          </button>
        </li>
      {/each}
    </ol>
  {:else}
    <p>최근 10분 안에 찍은 사진이 없습니다.</p>
  {/if}
</section>

<style>
  section { min-height: 0; display: flex; flex-direction: column; gap: 10px; }
  .intro { display: flex; align-items: center; justify-content: space-between; line-height: 1.4; }
  h2 { font-size: 18px; margin: 0; letter-spacing: -.5px; }
  span, small, p { color: var(--muted); font-weight: 450; }
  .intro span, small { font-size: 12px; }
  ol { list-style: none; margin: 0 -4px; padding: 4px; overflow: auto; }
  li+li { margin-top: 6px; }
  button {
    display: flex; width: 100%; align-items: center; padding: 8px 10px; border-radius: 13px;
    gap: 12px; text-align: left; border: 1px solid var(--line); background: var(--panel);
  }
  button:hover { background: var(--surface); }
  button[aria-current] { background: var(--tint); border-color: var(--ring); }
  .thumb { background: var(--surface); border-radius: 6px; width: 60px; height: 42px; overflow: hidden; }
  img { width: 100%; height: 100%; object-fit: contain; }
  .caption { flex: 1; }
  strong { display: block; font-size: 13px; font-variant-numeric: tabular-nums; }
  em { background: var(--accent); color: #133d35; border-radius: 6px; padding: 3px 6px; font-weight: 700; font-style: normal; font-size: 11px; }
  p { text-align: center; margin: auto; }
  @media(max-width: 354px) { em { display: none; } }
</style>
