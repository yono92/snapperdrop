use std::ffi::OsStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Capture,
    Recent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    User(Action),
    #[cfg(windows)]
    SignIn,
}

impl Launch {
    pub fn forward(self) -> Option<Action> {
        match self {
            Self::User(action) => Some(action),
            #[cfg(windows)]
            Self::SignIn => None,
        }
    }
}

#[cfg(windows)]
pub fn windows(args: &[std::ffi::OsString], portable: bool, startup_task: bool) -> Option<Launch> {
    if (portable && args.len() == 1 && args[0] == "--startup")
        || (!portable && startup_task && args.is_empty())
    {
        return Some(Launch::SignIn);
    }
    parse(args).map(Launch::User)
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
    #[cfg(windows)]
    #[test]
    fn sign_in_is_never_forwarded_or_inferred_from_other_arguments() {
        let zip = ["--startup".into()];
        assert_eq!(windows(&zip, true, false), Some(Launch::SignIn));
        assert_eq!(windows(&zip, false, false), None);
        assert_eq!(windows(&[], false, true), Some(Launch::SignIn));
        assert_eq!(Launch::SignIn.forward(), None);
        assert_eq!(windows(&[], true, false).unwrap().forward(), Some(Action::Recent));
        assert_eq!(windows(&["--recent".into()], false, true).unwrap().forward(), Some(Action::Recent));
        for extra in ["--capture", "--recent", "--startup", "path", "https://example.org"] {
            assert!(windows(&["--startup".into(), extra.into()], true, false).is_none());
        }
    }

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
