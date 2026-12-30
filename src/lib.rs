mod app;
mod domain;
mod i18n;
mod iced_ui;
mod platform;
mod preferences;
mod storage;

#[cfg(debug_assertions)]
fn fixture_count() -> Option<usize> {
    let mut args = std::env::args_os().skip(1);
    let count: usize = args.next()?.to_str()?.strip_prefix("--fixtures=")?.parse().ok()?;
    (args.next().is_none() && (1..=5).contains(&count)).then_some(count)
}

pub fn run() {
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
