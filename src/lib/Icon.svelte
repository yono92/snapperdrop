<script lang="ts">
  const paths = {
    back: 'm10 5-7 7 7 7M3 12h18',
    add: 'M12 5v14M5 12h14',
    edit: 'M15 5l4 4M4 20l4.5-1L21 6.5a1.5 1.5 0 0 0 0-2L19.5 3a1.5 1.5 0 0 0-2 0L5 15.5 4 20Z',
    mask: 'M3 6h18v12H3zM5 15l5-6m-1 6 5-6m-1 6 5-6',
    pointer: 'M4 20 20 4M7 4h13v13',
    undo: 'm9 4-6 6 6 6M3 10h10a7 7 0 0 1 7 7v2',
    redo: 'm15 4 6 6-6 6m6-6H11a7 7 0 0 0-7 7v2',
    vertical: 'M4 3h16v7H4zM4 14h16v7H4z',
    horizontal: 'M3 4h7v16H3zM14 4h7v16h-7z',
    zoom: 'M16 16l5 5M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0ZM6.5 10h7M10 6.5v7',
    close: 'M6 6l12 12M18 6 6 18',
    down: 'm6 9 6 6 6-6',
    arrow: 'm9 6 6 6-6 6',
    capture: 'M8 3H5a2 2 0 0 0-2 2v3m13-5h3a2 2 0 0 1 2 2v3M3 16v3a2 2 0 0 0 2 2h3m13-5v3a2 2 0 0 1-2 2h-3M8 12h8m-4-4v8',
    clock: 'M3 5v5h5M3 10a9 9 0 1 1 1.4 7M12 7v5l3.5 2',
    copy: 'M7 15H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v2M11 9h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2Z',
    remove: 'M7 12h10M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
    trash: 'M3 6h18M9 6V3h6v3m-10 0 1 14a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1l1-14M10 10v7m4-7v7',
    cursor: 'm4 3 16 7-7 2.5L10.5 20ZM14 14l6 6',
    check: 'm4 12 5 5L20 6',
    download: 'M12 3v12m-5-5 5 5 5-5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4',
    info: 'M12 11v5m0-9v.5M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z',
    power: 'M12 2v9M6 5a9 9 0 1 0 12 0',
    keyboard: 'M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2ZM6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 15h8',
  };
  let { name, size = 18 }: { name: keyof typeof paths; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.85"
  stroke-linecap="round" stroke-linejoin="round" fill="none" aria-hidden="true">
  <path d={paths[name]}/>
</svg>
