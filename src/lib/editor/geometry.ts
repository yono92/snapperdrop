import type { Draft, Job, Layout, Mark, Photo } from '../ipc';

export type Point = { x:number; y:number };
export type Size = { width:number; height:number };
export type Frame = Size & {
  layout: Layout;
  parts: Array<Point & {index:number; photo:Photo}>;
};
export type History = { done:Mark[]; undone:Mark[] };

const maxPixels = 48_000_000;
const maxSide = 32_768;
export const markLimit = 32;
export const maskColor = '#17252b';
export const arrowColor = '#ef462d';

export function layoutPlan(photos:Photo[], layout:Layout, index:number):Frame | null {
  const single = layout === 'single';
  if (!photos.length || photos.length > 5 || (single ? !photos[index] : photos.length < 2)) return null;
  const frame:Frame = {layout,width:0,height:0,parts:[]};
  for (const [i,photo] of photos.entries()) {
    if (single && i !== index) continue;
    const x = layout === 'horizontal' ? frame.width : 0;
    const y = layout === 'vertical' ? frame.height : 0;
    const {widthPx,heightPx} = photo;
    if (![widthPx,heightPx].every(n => Number.isInteger(n) && n > 0)) return null;
    frame.width = Math.max(frame.width,x+widthPx);
    frame.height = Math.max(frame.height,y+heightPx);
    if (frame.width > maxSide || frame.height > maxSide || frame.width*frame.height > maxPixels) return null;
    frame.parts.push({x,y,index:i,photo});
  }
  return frame;
}

export const clamp = (value:number, max:number) => Math.max(0,Math.min(value,max));

// SVG의 xMidYMid meet와 동일한 비율이다. 빈 여백은 그리기 시작점이 될 수 없다.
export function project(box: Size & {left:number;top:number}, size:Size, clientX:number, clientY:number,
  clampOutside:boolean):Point | null {
  const scale = Math.min(box.width/size.width,box.height/size.height);
  if (!Number.isFinite(scale) || scale <= 0) return null;
  const x = (clientX-box.left - (box.width-size.width*scale)/2)/scale;
  const y = (clientY-box.top - (box.height-size.height*scale)/2)/scale;
  if (!Number.isFinite(x) || !Number.isFinite(y) ||
      (!clampOutside && (x<0 || y<0 || x>size.width || y>size.height))) return null;
  return {x:clamp(x,size.width),y:clamp(y,size.height)};
}

export function markFor(kind:Mark['kind'], a:Point, b:Point):Mark | null {
  if (![a.x,a.y,b.x,b.y].every(n=>Number.isFinite(n) && n>=0)) return null;
  if (kind === 'mask') {
    if (a.x === b.x || a.y === b.y) return null;
    return {kind,x1:Math.floor(Math.min(a.x,b.x)), y1:Math.floor(Math.min(a.y,b.y)),
      x2:Math.ceil(Math.max(a.x,b.x)), y2:Math.ceil(Math.max(a.y,b.y))};
  }
  const [x1,y1,x2,y2] = [a.x,a.y,b.x,b.y].map(Math.round);
  return Math.hypot(x2-x1,y2-y1) < 2 ? null : {kind,x1,y1,x2,y2};
}

export function arrowPoints(mark:Mark, frame:Size):Point[] {
  const {x2:x,y2:y} = mark;
  const dx = x-mark.x1, dy = y-mark.y1;
  const len = Math.hypot(dx,dy);
  if (!len) return [];
  const u = dx/len, v = dy/len;
  const width = Math.max(3,Math.min(64,Math.round(Math.max(frame.width,frame.height)/150)));
  const half = Math.min(width/2,len/4);
  const head = Math.min(7*half,len*0.48);
  const offset = (along:number,side:number) => ({ x:x-u*along-v*side, y:y-v*along+u*side });
  return [{x,y},offset(head,3*half),offset(head,half),offset(len,half),
    offset(len,-half),offset(head,-half),offset(head,-3*half)];
}

function area(mark:Mark) {
  return mark.kind === 'mask' ? Math.abs((mark.x2-mark.x1)*(mark.y2-mark.y1)) : 0;
}

export function canAdd(marks:Mark[], mark:Mark) {
  return marks.length < markLimit && marks.reduce((n,m)=>n+area(m),area(mark)) <= maxPixels*4;
}

export function steps(history:History, action:'undo'|'redo'|Mark):History {
  const {done,undone} = history;
  if (action === 'undo') return done.length ?
    {done:done.slice(0,-1),undone:[...undone,done.at(-1)!]} : history;
  if (action === 'redo') return undone.length ?
    {done:[...done,undone.at(-1)!],undone:undone.slice(0,-1)} : history;
  return canAdd(done,action) ? {done:[...done,action],undone:[]} : history;
}

export function request(job:Job, frame:Frame, marks:Mark[]): Draft {
  const valid = !job.result && frame.parts.every(({index,photo},i) =>
    (frame.layout === 'single' || index === i) && job.photos[index]?.id === photo.id);
  if (!valid || (frame.layout === 'single' ? !marks.length || frame.parts.length !== 1 :
      frame.parts.length !== job.photos.length)) throw Error('사진을 다시 선택하세요.');
  return {jobId:job.id,revision:job.revision,layout:frame.layout,
    photoIds:frame.parts.map(p=>p.photo.id),marks:marks.map(m=>({...m}))};
}
