mod app;
mod domain;
mod i18n;
mod iced_ui;
mod mcp;
mod platform;
mod preferences;
mod storage;
mod updates;

#[cfg(debug_assertions)]
fn fixture_count() -> Option<usize> {
    let mut args = std::env::args_os().skip(1);
    let count: usize = args.next()?.to_str()?.strip_prefix("--fixtures=")?.parse().ok()?;
    (args.next().is_none() && (1..=5).contains(&count)).then_some(count)
}

pub fn run() {
    // A client starts a separate stdio process. Never launch the UI or updater here.
    if std::env::args_os().skip(1).eq([std::ffi::OsString::from("--mcp")]) {
        crate::mcp::run();
        return;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--apply-update")) {
        let mut args = std::env::args_os().skip(2);
        let pid = args.next().and_then(|s| s.to_str()?.parse::<u32>().ok());
        if args.next().is_some() || !pid.is_some_and(|pid| pid > 0 && updates::apply(pid).is_ok()) {
            std::process::exit(1);
        }
        return;
    }
    if iced_ui::run().is_err() {
        eprintln!(
            "{}",
            preferences::Preferences::load(preferences::Preferences::path().as_deref())
                .locale
                .language()
                .startup()
        );
        std::process::exit(1);
    }
}
