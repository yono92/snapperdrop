use super::{Code, Store};
use std::path::PathBuf;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_and_no_partial_delivery() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::fixtures(root.path(), 5).unwrap();
        let (all, _) = store.delivery(&[0,1,2,3,4]).unwrap();
        for (i, path) in all.iter().enumerate() {
            assert!(path.to_string_lossy().ends_with(&format!("-{:02}.png", i+1)));
        }
        assert_eq!(store.delivery(&[1]).unwrap().0, vec![all[1].clone()]);
        std::fs::remove_file(&all[3]).unwrap();
        assert_eq!(store.delivery(&[0,1,2,3,4]).unwrap_err(), Code::FileUnavailable);
        assert!(all[1].exists());
    }

    #[test]
    fn refuses_a_file_changed_after_capture_even_when_its_name_is_the_same() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::fixtures(root.path(), 2).unwrap();
        let paths = store.delivery(&[0, 1]).unwrap().0;
        std::fs::write(&paths[1], b"replacement").unwrap();
        assert_eq!(store.delivery(&[0, 1]).unwrap_err(), Code::FileUnavailable);
        assert_eq!(store.original(1).unwrap_err(), Code::FileUnavailable);
        assert!(store.delivery(&[0]).is_ok());
    }
}

impl Store {
    pub fn delivery(&self, indices: &[usize]) -> Result<(Vec<PathBuf>,Vec<u8>),Code> {
        let &first = indices.first().ok_or(Code::InvalidSelection)?;
        if !self.session.valid() { return Err(Code::FileUnavailable); }
        let mut paths = Vec::with_capacity(indices.len());
        for &i in indices {
            let file = self.files.get(i).ok_or(Code::InvalidSelection)?;
            if file.png_ref != self.session.path(i) || !file.png_ref.is_absolute()
                || !file.stamp.matches(&file.png_ref) {
                return Err(Code::FileUnavailable);
            }
            paths.push(file.png_ref.clone());
        }
        Ok((paths, self.files[first].preview.to_vec()))
    }
}
