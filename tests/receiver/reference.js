'use strict';

// 007 수신 시험 전용 기준 이미지. 앱의 좌표 변환·합성 코드나 전달된 파일의 크기를 사용하지 않는다.
globalThis.SnapperReference = (() => {
  const motions = new Map([
    ['forward', [[4,3]]],
    ['reverse', [[-4,-3]]],
    ['overlap', [[4,3],[2,5]]],
    ['bottom', [[32,20]]],
    ['top', [[-32,-20]]],
  ]);

  function instructions(mode, choice) {
    if (mode === 'varied') return '합치기용 크기로 찍은 원본을 순서대로 선택하세요.';
    if (mode === 'horizontal' || mode === 'vertical') {
      return '합치기용 크기를 켜고 01번부터 ' + choice + '장 촬영 후 ' +
        (mode === 'horizontal' ? '가로' : '세로') + '로 합치세요. 표시 없이 결과 한 장을 놓습니다.';
    }
    if (mode !== 'mask' || !motions.has(choice)) return '';
    const keys = motions.get(choice).map(([dx,dy]) => 'Enter ' +
      (dx > 0 ? '→' : '←') + '×' + Math.abs(dx) + ' ' +
      (dy > 0 ? '↓' : '↑') + '×' + Math.abs(dy) + ' Enter');
    return '01번 패턴 한 장에서 ‘가리기’를 선택하고 ' + keys.join(', 이어서 ') +
      ' 순으로 누르세요. 결과 한 장을 놓습니다.';
  }

  function reference(mode, choice, scale) {
    const { pattern } = globalThis.SnapperPattern;
    const ref = pattern(scale, 1);
    if (!ref) return null;
    if (mode === 'mask') {
      if (!motions.has(choice)) return null;
      const { width, height, data } = ref;
      const zone = new Uint8Array(width * height);
      for (const [dx,dy] of motions.get(choice)) {
        // 256 × 160 패턴에서 한 번에 CSS 4픽셀. 가운데에서 출발해 오른쪽·아래쪽 경계를 제외한다.
        const x1 = (128 + Math.min(0, dx) * 4) * scale;
        const x2 = (128 + Math.max(0, dx) * 4) * scale;
        const y1 = (80 + Math.min(0, dy) * 4) * scale;
        const y2 = (80 + Math.max(0, dy) * 4) * scale;
        for (let y = y1; y < y2; y++) {
          for (let x = x1; x < x2; x++) {
            const i = y * width + x;
            data.set([23,37,43,255], 4*i);
            zone[i] = 1;
          }
        }
      }
      return { ...ref, zone, label:'가리기 · ' + choice };
    }
    if (!['vertical','horizontal'].includes(mode) || !['2','3','5'].includes(choice)) return null;
    const horizontal = mode === 'horizontal';
    const n = Number(choice);
    // 한 장씩 폭은 16, 높이는 8씩 작아진다. 등차수열로 결과 크기를 독립 계산한다.
    const width = horizontal ? (256*n - 8*n*(n-1))*scale : ref.width;
    const height = horizontal ? ref.height : (160*n - 4*n*(n-1))*scale;
    const data = new Uint8ClampedArray(width*height*4).fill(255);
    const zone = new Uint8Array(width*height).fill(1);
    let offset = 0;
    for (let id=1; id<=n; id++) {
      const image = pattern(scale, id, true);
      for (let row=0; row<image.height; row++) {
        const start = offset + row * width;
        const src = row * image.width * 4;
        data.set(image.data.subarray(src, src + image.width*4), start*4);
        zone.fill(0, start, start + image.width);
      }
      offset += horizontal ? image.width : image.height * width;
    }
    return {width,height,data,zone,label:n+'장 '+(horizontal?'가로':'세로')+' 합치기'};
  }
  return { instructions, reference };
})();
