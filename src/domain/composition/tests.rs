use super::*;

fn source() -> Job {
    Job {
        id: "job".into(), revision: 7, result: None, expires_at: 0,
        photos: (0..5).map(|i| Photo { id: format!("p{i}"), width_px: 20+i, height_px: 10-i }).collect(),
    }
}

fn draft(job: &Job, layout: Layout) -> Draft {
    Draft { layout, job_id: job.id.clone(), revision: job.revision,
        photo_ids: job.photos.iter().map(|p| p.id.clone()).collect(), marks: vec![] }
}

#[test]
fn full_album_has_no_gaps_or_reordering() {
    for count in [2,3,5] {
        let mut job = source();
        job.photos.truncate(count);
        for dir in [Layout::Horizontal, Layout::Vertical] {
            let plan = Plan::checked(&job, draft(&job, dir)).unwrap();
            assert_eq!(plan.parts.len(), count);
            let (mut x, mut y) = (0, 0);
            for (i,part) in plan.parts.iter().enumerate() {
                assert_eq!((part.index,part.x,part.y), (i,x,y));
                if dir == Layout::Horizontal { x += part.width; } else { y += part.height; }
            }
            let expected = if dir == Layout::Horizontal { (x,10) } else { (job.photos[count-1].width_px,y) };
            assert_eq!((plan.width, plan.height), expected);
        }
    }
}

#[test]
fn no_foreign_partial_or_stale_source_and_no_unbounded_layout() {
    let mut job = source();
    for issue in 0..6 {
        let mut request = draft(&job,Layout::Vertical);
        match issue {
            0 => request.photo_ids.swap(1,2),
            1 => request.photo_ids[2] = "outside".into(),
            2 => { request.photo_ids.pop(); }
            3 => request.photo_ids[1] = request.photo_ids[0].clone(),
            4 => request.revision -= 1,
            _ => request.job_id = "other".into(),
        }
        assert!(Plan::checked(&job,request).is_err());
    }
    for (width,height) in [(u32::MAX,1),(8000,6001),(0,4),(32769,1)] {
        job.photos[0].width_px = width;
        job.photos[0].height_px = height;
        assert!(Plan::checked(&job,draft(&job,Layout::Vertical)).is_err());
    }
}

#[test]
fn mark_limits_match_the_result_and_empty_single_is_not_a_new_photo() {
    let job = source();
    let apply = |marks| {
        let mut req = draft(&job, Layout::Single);
        req.photo_ids = vec!["p2".to_owned()];
        req.marks = marks;
        Plan::checked(&job, req)
    };
    let cover = Mark { kind: Tool::Mask, x1: 22, x2: 0, y1: 8, y2: 0 };
    assert_eq!(apply(vec![cover]).unwrap().parts[0].index, 2);
    assert!(apply(vec![]).is_err());
    assert!(apply(vec![cover;33]).is_err());
    for bad in [Mark{x1:23,..cover},Mark{y2:9,..cover},Mark{x1:0,..cover},
        Mark{kind:Tool::Arrow,x1:1,y1:1,..cover}] {
        assert!(apply(vec![bad]).is_err());
    }
}
