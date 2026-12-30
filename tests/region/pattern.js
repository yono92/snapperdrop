'use strict';

// file://에서도 열 수 있도록 별도 서버나 모듈 로더에 의존하지 않는다.
globalThis.SnapperPattern = (() => {
  const cssWidth = 256;
  const cssHeight = 160;
  const supported = [1, 1.25, 1.5, 2];

  function pattern(scale, number = 1, varied = false) {
    if (!supported.includes(scale) || !Number.isInteger(number) || number < 1 || number > 5) return null;
    const index = varied ? number - 1 : 0;
    const width = (cssWidth - 16 * index) * scale;
    const height = (cssHeight - 8 * index) * scale;
    const data = new Uint8ClampedArray(width * height * 4);
    const colors = [
      [12, 65, 65], [138, 221, 103], [255, 209, 98], [63, 122, 204],
      [240, 110, 79], [240, 250, 230], [0, 121, 100], [213, 137, 237],
    ];
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const n = 4 * (y * width + x);
        const cell = Math.floor(x / (32 * scale)) + 3 * Math.floor(y / (32 * scale)) + number - 1;
        const line = x === 0 || y === 0 || x === width - 1 || y === height - 1;
        const dot = (x === 7 || y === height - 10) && (x + y) % 4 < 2;
        const rgb = line ? [1, 14, 26] : dot ? [255, 255, 255] : colors[cell % colors.length];
        data[n] = rgb[0];
        data[n + 1] = rgb[1];
        data[n + 2] = rgb[2];
        data[n + 3] = 255;
      }
    }
    return { width, height, data };
  }

  function compare(reference, actual) {
    const { width, height, data } = reference;
    if (actual.width !== width || actual.height !== height || actual.data?.length !== data.length) {
      return { matches: false, kind: 'dimensions' };
    }
    let errors = 0;
    let edge = 0;
    let zoneErrors = 0;
    for (let i = 0; i < data.length; i += 4) {
      if (data[i] === actual.data[i] && data[i+1] === actual.data[i+1] &&
          data[i+2] === actual.data[i+2] && data[i+3] === actual.data[i+3]) continue;
      const index = i / 4;
      if (reference.zone?.[index]) zoneErrors++;
      if (index < width || index >= width * (height - 1) ||
          index % width === 0 || index % width === width - 1) edge++;
      errors++;
    }
    const result = { matches: errors === 0, kind: 'pixels', errors, edge };
    if (reference.zone) result.zoneErrors = zoneErrors;
    return result;
  }

  function header(bytes) {
    const signature = [137, 80, 78, 71, 13, 10, 26, 10];
    if (bytes.byteLength < 24) return null;
    const view = new DataView(bytes);
    if (signature.some((value, i) => view.getUint8(i) !== value) ||
        view.getUint32(8) !== 13 || view.getUint32(12) !== 0x49484452) return null;
    return { width: view.getUint32(16), height: view.getUint32(20) };
  }
  async function pixels(png, ref) {
    const bitmap = await createImageBitmap(png, { colorSpaceConversion: 'none' });
    try {
      if (bitmap.width !== ref.width || bitmap.height !== ref.height) return { matches: false, kind: 'dimensions' };
      const surface = document.createElement('canvas');
      surface.width = ref.width;
      surface.height = ref.height;
      const ctx = surface.getContext('2d');
      ctx.drawImage(bitmap, 0, 0);
      return compare(ref, ctx.getImageData(0, 0, ref.width, ref.height));
    } finally {
      bitmap.close();
    }
  }
  return { pattern, compare, header, pixels };
})();
