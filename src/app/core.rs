//! 파일 전달을 예약하고 드래그가 끝날 때까지 저장소를 유지한다.
use crate::{
    domain::{Book, Code, Selection},
    storage::{cleanup, Store},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

pub type Library = Book<Arc<Store>>;

pub fn library(root: &Path) -> Result<Library, Code> {
    cleanup::sweep(root);
    #[cfg(debug_assertions)]
    if let Some(count) = crate::fixture_count() {
        let mut book = Book::new();
        let data = Arc::new(Store::fixtures(root, count)?);
        let sizes = data.dimensions();
        book.add_fixtures(data, &sizes)?;
        return Ok(book);
    }
    Ok(Book::new())
}

pub fn release(root: &Path, retired: Vec<(Arc<Store>, Vec<Duration>)>, now: Instant) {
    for (files, holds) in retired {
        let _ = files.release(&holds, now);
    }
    cleanup::sweep(root);
}

pub enum Delivery {
    Photos(Transfer),
    Video(Arc<crate::storage::video::Movie>),
}
impl Delivery {
    pub fn delivery(self)->Result<(Vec<PathBuf>,Vec<u8>),Code>{
        match self {Self::Photos(transfer)=>transfer.delivery(),Self::Video(movie)=>movie.delivery()}
    }
}

pub struct Transfer {
    pub id: u64,
    files: Arc<Store>,
    indices: Vec<usize>,
}

impl Transfer {
    pub fn reserve(book: &mut Library, selection: Selection, now: Instant) -> Result<Self, Code> {
        let (id, files, indices) = book.drag(selection, now)?;
        Ok(Self { id, files, indices })
    }

    // 실패하더라도 호출자는 같은 시도 번호로 finish_drag(Failed)를 한 번 정산한다.
    pub fn delivery(self) -> Result<(Vec<PathBuf>, Vec<u8>), Code> {
        self.files.delivery(&self.indices)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod launch_tests;
