// 합성 시료를 그리는 독립 미리보기 전용 코드다. 앱은 Rust가 만든 결과 축소본만 사용한다.
import { arrowColor, arrowPoints, layoutPlan, maskColor } from '../../src/lib/editor/geometry';
import type { Draft, Job, Photo } from '../../src/lib/ipc';

type Saved = { photos:Photo[]; png:ArrayBuffer };

export function compositions(get:(id:string)=>ArrayBuffer) {
  const results = new WeakMap<Job,Saved>();
  function thumbnail(job:Job, id:string) {
    if (!job.photos.some(photo => photo.id === id)) throw {code:'INVALID_SELECTION'};
    if (job.result) {
      const output = results.get(job);
      if (!output) throw {code:'FILE_UNAVAILABLE'};
      return output.png.slice(0);
    }
    return get(id);
  }
  async function compose(job: Job, draft:Draft) {
    if (job.result || job.id !== draft.jobId || job.revision !== draft.revision) throw {code:'STALE_JOB'};
    const selected = job.photos.findIndex(p=>p.id===draft.photoIds[0]);
    const frame = layoutPlan(job.photos,draft.layout,selected);
    if (!frame || frame.parts.length !== draft.photoIds.length ||
        frame.parts.some((p,i)=>p.photo.id!==draft.photoIds[i])) throw {code:'INVALID_SELECTION'};
    const canvas = new OffscreenCanvas(frame.width,frame.height);
    const ctx = canvas.getContext('2d');
    if (!ctx) throw {code:'STORAGE_FAILED'};
    ctx.fillStyle = '#fff';
    ctx.fillRect(0,0,frame.width,frame.height);
    for (const part of frame.parts) {
      const image = await createImageBitmap(new Blob([get(part.photo.id)],{type:'image/png'}));
      try { ctx.drawImage(image,part.x,part.y); } finally { image.close(); }
    }
    for (const m of draft.marks.filter(m=>m.kind==='arrow')) {
      const points = arrowPoints(m,frame);
      ctx.fillStyle = arrowColor;
      ctx.beginPath();
      for (const p of points) ctx.lineTo(p.x,p.y);
      ctx.closePath();
      ctx.fill();
    }
    ctx.fillStyle = maskColor;
    for (const m of draft.marks.filter(m=>m.kind==='mask')) {
      ctx.fillRect(m.x1,m.y1,m.x2-m.x1,m.y2-m.y1);
    }
    const png = await (await canvas.convertToBlob({type:'image/png'})).arrayBuffer();
    if (job.revision !== draft.revision) throw {code:'STALE_JOB'};
    results.set(job, {png,photos:job.photos});
    job.result = draft.layout==='single' ? 'annotated' : 'combined';
    job.revision++;
    job.photos = [{id:'result-'+job.id+'-'+job.revision,widthPx:frame.width,heightPx:frame.height}];
  }
  function restore(job: Job, data:{jobId:string;revision?:number;confirmReveal?:boolean}) {
    const prev = results.get(job);
    if (!prev || job.id!==data.jobId || job.revision!==data.revision || data.confirmReveal!==true) {
      throw {code:'STALE_JOB'};
    }
    job.photos = prev.photos;
    job.revision++;
    delete job.result;
    results.delete(job);
  }
  return {thumbnail,compose,restore};
}
