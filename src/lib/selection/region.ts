export type Region = { x1: number; y1: number; x2: number; y2: number };
export type Point = [number, number];
export type Grid = readonly [number, number, number, number];
export type Display = { grid: Grid; scale: number };

// WebView 배율은 소수 정밀도가 다를 수 있다. 실제 확대가 적용된 때만 좌표를 보정한다.
export function selectionSpace(dpr: number, fallback: Point, display?: Display) {
  const scale = display?.scale ?? dpr;
  const ratio = Math.abs(scale - dpr) < 1e-6 ? scale : dpr;
  const grid = display?.grid;
  const viewport: Point = grid ? [grid[0] / ratio, grid[1] / ratio] : fallback;
  return {
    ratio, viewport,
    point: (p: Point) => aligned(p, ratio, grid),
    logical(rect: Region | null) {
      if (!rect || ratio === scale) return rect;
      const convert = (p: number) => p * ratio / scale;
      return {
        x1: convert(rect.x1), y1: convert(rect.y1),
        x2: convert(rect.x2), y2: convert(rect.y2),
      };
    },
  };
}

export function aligned(point: Point, ratio: number, grid?: Grid): Point {
  if (!grid || !Number.isFinite(ratio) || ratio <= 0) return point;
  const axis = (value: number, pixels: number, steps: number) => {
    if (steps >= pixels || steps < 1) return value;
    const nearest = Math.round(value * ratio * steps / pixels);
    return Math.round(nearest * pixels / steps) / ratio;
  };
  return [axis(point[0], grid[0], grid[2]), axis(point[1], grid[1], grid[3])];
}

export function pixelLength(a: number, b: number, ratio: number) {
  const edge = (value: number) => {
    const px = value * ratio;
    return Math.abs(px - Math.round(px)) < 1e-8 ? Math.round(px) : px;
  };
  return Math.ceil(edge(Math.max(a, b))) - Math.floor(edge(Math.min(a, b)));
}

export function selectionId(label: string) {
  const match = /^selection-([1-9]\d*)-(?:0|[1-9]\d*)$/.exec(label);
  const id = Number(match?.[1]);
  return Number.isSafeInteger(id) ? id : null;
}

export function rectangle(start: Point, end: Point, [width, height]: Point): Region | null {
  if (![...start, ...end, width, height].every(Number.isFinite) || width <= 0 || height <= 0) {
    return null;
  }
  const clip = (x: number, max: number) => Math.max(0, Math.min(max, x));
  const x1 = clip(start[0], width);
  const x2 = clip(end[0], width);
  const y1 = clip(start[1], height);
  const y2 = clip(end[1], height);
  return x1 === x2 || y1 === y2 ? null : { x1, y1, x2, y2 };
}
