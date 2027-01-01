//! Optional local OCR. Send PNG bytes through stdin without exposing a temporary pathname.
use crate::{domain::Code, storage::Store};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn local(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

pub(crate) fn open_folder(path: &Path) -> Result<(), Code> {
    #[cfg(windows)]
    let program =
        PathBuf::from(std::env::var_os("SystemRoot").ok_or(Code::StorageFailed)?).join("explorer.exe");
    #[cfg(target_os = "macos")]
    let program = PathBuf::from("/usr/bin/open");
    #[cfg(target_os = "linux")]
    let program = PathBuf::from("/usr/bin/xdg-open");
    if !path.is_absolute() || !path.is_dir() || !program.is_absolute() {
        return Err(Code::StorageFailed);
    }
    local(&program)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|_| Code::StorageFailed)
}

fn binary() -> Option<PathBuf> {
    #[cfg(windows)]
    let paths = [PathBuf::from(std::env::var_os("ProgramFiles")?)
        .join("Tesseract-OCR")
        .join("tesseract.exe")];
    #[cfg(unix)]
    let paths = [
        "/usr/bin/tesseract",
        "/opt/homebrew/bin/tesseract",
        "/usr/local/bin/tesseract",
    ]
    .map(PathBuf::from);
    paths.into_iter().find(|p| p.is_absolute() && p.is_file())
}

fn run(mut command: Command) -> Result<String, Code> {
    let mut out = tempfile::tempfile().map_err(|_| Code::StorageFailed)?;
    let output = out.try_clone().map_err(|_| Code::StorageFailed)?;
    let mut child = command
        .stdout(output)
        .spawn()
        .map_err(|_| Code::AreaUnavailable)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(Code::CaptureFailed),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Code::CaptureFailed);
            }
        }
    }
    let mut text = String::new();
    out.seek(SeekFrom::Start(0)).map_err(|_| Code::StorageFailed)?;
    out.take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|_| Code::StorageFailed)?;
    if text.len() > 1_048_576 {
        return Err(Code::StorageFailed);
    }
    Ok(text)
}

fn languages(installed: &str) -> Option<&'static str> {
    let has = |name| installed.lines().any(|line| line.trim() == name);
    match (has("kor"), has("eng")) {
        (true, true) => Some("kor+eng"),
        (true, false) => Some("kor"),
        (false, true) => Some("eng"),
        _ => None,
    }
}

fn recognize(program: &Path, file: File) -> Result<String, Code> {
    let mut list = local(program);
    list.arg("--list-langs");
    let available = run(list)?;
    let lang = languages(&available).ok_or(Code::AreaUnavailable)?;
    let mut cmd = local(program);
    cmd.args(["stdin", "stdout", "-l", lang]).stdin(file);
    let text = run(cmd)?.trim().to_owned();
    if text.is_empty() {
        return Err(Code::InvalidSelection);
    }
    Ok(text)
}

pub(crate) fn ocr(files: &Store, index: usize) -> Result<String, Code> {
    let program = binary().ok_or(Code::AreaUnavailable)?;
    recognize(&program, files.open(index)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Tesseract and the settings-en fixture"]
    fn local_ocr_process_reads_the_settings_example() {
        let program = std::env::var_os("SNAPPER_TEST_TESSERACT")
            .map(PathBuf::from)
            .or_else(binary)
            .expect("install Tesseract");
        let file = File::open("assets/settings-en.png").unwrap();
        let recognized = recognize(&program, file).unwrap();
        assert!(recognized.contains("SnapperDrop") && recognized.contains("Language"));
    }

    #[test]
    fn ocr_uses_only_installed_languages() {
        assert_eq!(languages("eng\r\nkor\r\nosd"), Some("kor+eng"));
        assert_eq!(languages("kor"), Some("kor"));
        assert_eq!(languages("test/eng\nosd"), None);
    }
}
