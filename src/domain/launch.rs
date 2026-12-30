use std::ffi::OsStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Capture,
    Recent,
}

pub fn parse(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<Action> {
    let mut iter = args.into_iter();
    let Some(arg) = iter.next() else {
        return Some(Action::Recent);
    };
    if iter.next().is_some() {
        return None;
    }
    match arg.as_ref().to_str()? {
        "--capture" => Some(Action::Capture),
        "--recent" => Some(Action::Recent),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_accepts_only_unambiguous_commands() {
        assert_eq!(parse(std::iter::empty::<String>()), Some(Action::Recent));
        assert_eq!(parse(["--capture"]), Some(Action::Capture));
        assert_eq!(parse(["--recent"]), Some(Action::Recent));
        for bad in [
            vec!["--capture", "--recent"],
            vec!["--capture", "photo.png"],
            vec!["--capture=x"],
            vec!["--fixtures=1"],
            vec!["file:///tmp/a"],
            vec!["--RECENT"],
            vec![""],
        ] {
            assert_eq!(parse(bad), None);
        }
    }
}
