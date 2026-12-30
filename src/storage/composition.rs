//! 원본과 다른 세션에 결과를 한 번만 인코딩한다. 초안, 숨긴 픽셀, 원본 메타데이터는 쓰지 않는다.
use super::Store;
use crate::domain::{Code, composition::{Mark, Plan, Tool}};
use image::{imageops, Rgba, RgbaImage};
use std::path::Path;

#[cfg(test)]
mod tests;

const MASK: Rgba<u8> = Rgba([23,37,43,255]);
const ARROW: Rgba<u8> = Rgba([239,70,45,255]);

impl Store {
    pub fn composed(&self, root: &Path, plan: &Plan) -> Result<Self,Code> {
        let pixels = flatten(plan, |i| self.original(i))?;
        Self::captured(root, None, pixels)
    }
}

fn flatten(plan:&Plan, mut read:impl FnMut(usize)->Result<RgbaImage,Code>) -> Result<RgbaImage,Code> {
    let len = (plan.width as usize).checked_mul(plan.height as usize)
        .and_then(|n|n.checked_mul(4)).ok_or(Code::CompositionTooLarge)?;
    let mut filled = Vec::new();
    filled.try_reserve_exact(len).map_err(|_| Code::StorageFailed)?;
    filled.resize(len, 255);
    let mut image = RgbaImage::from_raw(plan.width,plan.height,filled).ok_or(Code::StorageFailed)?;
    for part in &plan.parts {
        let source = read(part.index)?;
        if source.dimensions() != (part.width,part.height) { return Err(Code::FileUnavailable); }
        imageops::replace(&mut image, &source, i64::from(part.x), i64::from(part.y));
    }
    draw_marks(&mut image, &plan.marks);
    Ok(image)
}

pub(crate) fn draw_marks(image: &mut RgbaImage, marks: &[Mark]) {
    for mark in marks.iter().filter(|m|m.kind == Tool::Arrow) {
        if (mark.x1,mark.y1) != (mark.x2,mark.y2) { paint_arrow(image,*mark); }
    }
    // 가림은 마지막에 쓴다. 혼합하거나 반투명한 가장자리를 남기지 않는다.
    for mark in marks.iter().filter(|m|m.kind == Tool::Mask) {
        for y in mark.y1.min(mark.y2)..mark.y1.max(mark.y2) {
            for x in mark.x1.min(mark.x2)..mark.x1.max(mark.x2) {
                image.put_pixel(x,y,MASK);
            }
        }
    }
}

// 미리보기와 같은 일곱 꼭짓점을 사용한다. 각 행에서 다각형의 내부 구간만 칠한다.
fn paint_arrow(image:&mut RgbaImage, mark:Mark) {
    let (w,h) = image.dimensions();
    let (x,y) = (f64::from(mark.x2), f64::from(mark.y2));
    let (dx,dy) = (x-f64::from(mark.x1),y-f64::from(mark.y1));
    let len = dx.hypot(dy);
    let (u,v) = (dx/len,dy/len);
    let half = ((f64::from(w.max(h))/150.0).round().clamp(3.0,64.0) / 2.0).min(len/4.0);
    let head = (7.0*half).min(len*0.48);
    let offset = |along:f64,side:f64| (x-u*along-v*side,y-v*along+u*side);
    let points = [(x,y),offset(head,3.0*half),offset(head,half),offset(len,half),
        offset(len,-half),offset(head,-half),offset(head,-3.0*half)];
    let low = points.iter().map(|p|p.1).fold(f64::INFINITY, f64::min).floor().max(0.0) as u32;
    let high = points.iter().map(|p|p.1).fold(0.0,f64::max).ceil().min(f64::from(h)) as u32;
    for row in low..high {
        let line = f64::from(row) + 0.5;
        let mut crossings = [0.0; 7];
        let mut count = 0;
        let mut prev = points[6];
        for point in points {
            if (point.1 > line) != (prev.1 > line) {
                crossings[count] = prev.0+(line-prev.1)*(point.0-prev.0)/(point.1-prev.1);
                count+=1;
            }
            prev = point;
        }
        crossings[..count].sort_unstable_by(f64::total_cmp);
        let col = |value:f64| (value-0.5).ceil().clamp(0.0,f64::from(w)) as u32;
        for pair in crossings[..count].chunks_exact(2) {
            for x in col(pair[0])..col(pair[1]) { image.put_pixel(x,row,ARROW); }
        }
    }
}
