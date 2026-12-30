use super::*;
use crate::domain::composition::{Layout, Draft};
use crate::domain::{Job, Photo};

fn set(sizes: &[(u32,u32)]) -> Job {
    Job { id:"j".into(), revision:1, result:None, expires_at:0,
        photos:sizes.iter().enumerate().map(|(i,&(width_px,height_px))| Photo {
            id:format!("p{i}"), width_px,height_px,
        }).collect() }
}

fn plan(job:&Job, layout:Layout, marks:Vec<Mark>) -> Plan {
    Plan::checked(job, Draft { job_id:job.id.clone(), revision:job.revision, layout,
        photo_ids:job.photos.iter().map(|p|p.id.clone()).collect(), marks }).unwrap()
}

#[test]
fn masks_replace_even_transparent_rgb_and_are_always_above_arrows() {
    let job = set(&[(80,60)]);
    let original = RgbaImage::from_fn(80,60, |x,y| Rgba([x as u8,y as u8,173,(x%3) as u8]));
    let a = Mark {kind:Tool::Mask,x1:12,y1:13,x2:64,y2:40};
    let b = Mark {kind:Tool::Mask,x1:80,y1:60,x2:40,y2:30};
    for mask in [a, Mark{x1:64,y1:40,x2:12,y2:13,..a}, b, Mark{x1:0,y1:0,..a}, Mark{x1:63,y1:39,..a}] {
        let render = plan(&job,Layout::Single,vec![mask]);
        let pixels = flatten(&render, |_|Ok(original.clone())).unwrap();
        for (x,y,p) in pixels.enumerate_pixels() {
            let inside = (mask.x1.min(mask.x2)..mask.x1.max(mask.x2)).contains(&x)
                && (mask.y1.min(mask.y2)..mask.y1.max(mask.y2)).contains(&y);
            assert_eq!(*p,if inside { MASK } else { *original.get_pixel(x,y) });
        }
    }
    let arrow = Mark {kind:Tool::Arrow, x1:2,y1:25,x2:73,y2:25};
    let pixels = flatten(&plan(&job,Layout::Single,vec![a,b,arrow]), |_| Ok(original.clone())).unwrap();
    assert_eq!(pixels.get_pixel(5,25), &ARROW);
    assert_eq!(pixels.get_pixel(20,25), &MASK);
    assert_eq!(pixels.get_pixel(50,35), &MASK);
    assert_eq!(pixels.get_pixel(79,59), &MASK);
}

#[test]
fn mixed_dimensions_preserve_original_pixels_order_and_white_margin() {
    for count in [2,3,5] {
        let sizes = [(2,4),(5,1),(3,6),(4,4),(2,3)];
        let job = set(&sizes[..count]);
        for layout in [Layout::Horizontal,Layout::Vertical] {
            let render = plan(&job,layout,vec![]);
            let mut opened = vec![];
            let color = |i:usize| Rgba([i as u8,42,17,128]);
            let pixels = flatten(&render,|i| {
                opened.push(i);
                Ok(RgbaImage::from_pixel(sizes[i].0,sizes[i].1,color(i)))
            }).unwrap();
            assert_eq!(opened, (0..count).collect::<Vec<_>>());
            for (x,y,p) in pixels.enumerate_pixels() {
                let hit = render.parts.iter().find(|a| x>=a.x && y>=a.y && x<a.x+a.width && y<a.y+a.height);
                assert_eq!(*p, hit.map_or(Rgba([255;4]), |a|color(a.index)));
            }
            assert!(flatten(&render,|_| Ok(RgbaImage::new(1,1))).is_err());
        }
    }
}

#[test]
fn flat_file_does_not_mutate_the_source_or_embed_covered_pixels() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::fixtures(root.path(), 1).unwrap();
    let original = store.original(0).unwrap();
    let (w,h) = original.dimensions();
    let render = plan(&set(&[(w,h)]),Layout::Single,vec![
        Mark{kind:Tool::Mask,x1:0,y1:0,x2:w,y2:h},
    ]);
    let result = store.composed(root.path(),&render).unwrap();
    assert!(result.original(0).unwrap().pixels().all(|p| *p == MASK));
    assert_eq!(store.original(0).unwrap(), original);
    assert_ne!(store.delivery(&[0]).unwrap().0, result.delivery(&[0]).unwrap().0);
}
