mod app;
mod domain;
mod iced_ui;
mod platform;
mod storage;

#[cfg(debug_assertions)]
fn fixture_count() -> Option<usize> {
    let mut args = std::env::args_os().skip(1);
    let count: usize = args.next()?.to_str()?.strip_prefix("--fixtures=")?.parse().ok()?;
    (args.next().is_none() && (1..=5).contains(&count)).then_some(count)
}

pub fn run() {
    if iced_ui::run().is_err() {
        eprintln!("SnapperDrop을 시작할 수 없습니다. 실행 환경과 인자를 확인하세요.");
        std::process::exit(1);
    }
}
