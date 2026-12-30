import { expect, test } from 'vitest';
import { arrowPoints, canAdd, layoutPlan, markFor, project, request, steps } from './geometry';
import type { Job, Mark } from '../ipc';

const photos = Array.from({length:5}, (_, i) => ({
  id:'p'+i, widthPx:20 + 3*i, heightPx:30 - i,
}));
const job: Job = {id:'j2', revision:5, photos, expiresAt:1};
const mask: Mark = {kind:'mask',x1:0,y1:0,x2:12,y2:12};

test('원본 크기로 세로·가로 합치기, 첫 행과 열의 빈 여백 및 순서를 맞춘다', () => {
  for (const size of [2,3,5]) {
    const active = photos.slice(0,size);
    for (const direction of ['vertical','horizontal'] as const) {
      const frame = layoutPlan(active, direction, 0)!;
      expect(frame.width).toBe(direction === 'vertical' ? active.at(-1)!.widthPx :
        active.reduce((sum,p) => sum+p.widthPx,0));
      expect(frame.height).toBe(direction === 'horizontal' ? 30 : active.reduce((sum,p) => sum+p.heightPx,0));
      let x=0,y=0;
      for (const [i,photo] of active.entries()) {
        expect(frame.parts[i]).toEqual({index:i,x,y,photo});
        if (direction === 'horizontal') x+=photo.widthPx;
        else y+=photo.heightPx;
      }
      expect(request({...job,photos:active},frame,[]).photoIds).toEqual(active.map(p=>p.id));
    }
  }
});

test('사진 한 장은 선택한 ID만 보내고 빈 표시·누락·과대 입력을 막는다', () => {
  const frame = layoutPlan(photos,'single',2)!;
  expect(request(job,frame,[mask])).toEqual({
    jobId:'j2',revision:5,photoIds:['p2'],layout:'single',marks:[mask],
  });
  expect(() => request(job,frame,[])).toThrow();
  for (const input of [[],[photos[1]],photos.concat(photos[0])]) {
    expect(layoutPlan(input,'vertical',0)).toBeNull();
  }
  expect(layoutPlan(photos,'single',-1)).toBeNull();
  const test = (widthPx:number,heightPx:number) => layoutPlan([{id:'p',widthPx,heightPx}],'single',0);
  expect(test(8000,6000)).not.toBeNull();
  for (const dim of [[0,1],[1.2,1],[1,32769],[8000,6001],[Infinity,1]]) expect(test(dim[0],dim[1])).toBeNull();
  expect(layoutPlan(photos.map(p=>({...p,widthPx:8000})),'horizontal',0)).toBeNull();
});

test('여백 시작을 무시하고 끝을 맞춘다. 가림은 역방향에서도 바깥 픽셀까지 덮는다', () => {
  const box = {left:10,top:20,width:400,height:300};
  const size = {width:400,height:200};
  expect(project(box,size,40,49,false)).toBeNull();
  expect(project(box,size,10,70,false)).toEqual({x:0,y:0});
  expect(project(box,size,480,300,true)).toEqual({x:400,y:200});
  expect(project({...box,width:0},size,20,40,false)).toBeNull();
  const a = {x:0.8,y:0.25},b={x:11.1,y:11.2};
  expect(markFor('mask',a,b)).toEqual(mask);
  expect(markFor('mask',b,a)).toEqual(mask);
  expect(markFor('mask',a,a)).toBeNull();
  expect(markFor('arrow',a,{x:0.9,y:0.8})).toBeNull();
});

test('화살촉은 수직·수평·대각선에서 지정한 끝점을 향하고 모든 꼭짓점이 유한하다', () => {
  for (const [x,y] of [[0,8],[8,0],[12,12],[8,13],[0,0]]) {
    const mark = markFor('arrow',{x:8,y:8},{x,y})!;
    const points = arrowPoints(mark,{width:20,height:20});
    expect(points[0]).toEqual({x,y});
    expect(points).toHaveLength(7);
    expect(points.every(p=>Number.isFinite(p.x) && Number.isFinite(p.y))).toBe(true);
  }
});

test('중단한 표시는 기록하지 않고 실행 취소 후 추가한 표시만 되살린다', () => {
  let history = {done:[mask],undone:[] as Mark[]};
  history = steps(history,'undo');
  expect(history.done).toHaveLength(0);
  expect(steps(history,'redo').done).toEqual([mask]);
  const arrow: Mark = {...mask,kind:'arrow'};
  expect(steps(steps(history,arrow),'redo').done).toEqual([arrow]);
  expect(canAdd(Array(32).fill(mask),mask)).toBe(false);
  const huge = {...mask,x2:8000,y2:6000};
  expect(canAdd(Array(3).fill(huge),huge)).toBe(true);
  expect(canAdd(Array(4).fill(huge),huge)).toBe(false);
});
