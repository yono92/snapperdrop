//! Per-user Windows integration. Only explicit settings commands may change startup.
use crate::domain::launch::{self, Launch};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR},
    ApplicationModel::{
        Activation::StartupTaskActivatedEventArgs, AppInstance, StartupTask, StartupTaskState as State,
    },
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FileDispositionInfo, SetFileInformationByHandle, DELETE, FILE_DISPOSITION_INFO,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        },
        System::{
            Com::{CoCreateInstance, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED, RO_INIT_SINGLETHREADED},
        },
        UI::{
            Shell::{
                FOLDERID_Startup, IShellLinkW, SHGetKnownFolderPath, ShellExecuteW, ShellLink,
                KF_FLAG_DEFAULT, SLGP_RAWPATH,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};
use windows_sys::Win32::{
    Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER},
    Storage::Packaging::Appx::GetCurrentPackageFullName,
};

const TASK_ID: &str = "SnapperDrop.Startup";
const MARKER: &str = "SnapperDrop.Startup.Portable.v1";
const ARG: &str = "--startup";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Portable,
    Store,
    Unknown,
}

pub fn package() -> Package {
    // SAFETY: Size-only query. Failure is never interpreted as an unpackaged install.
    match unsafe { GetCurrentPackageFullName(&mut 0, std::ptr::null_mut()) } {
        APPMODEL_ERROR_NO_PACKAGE => Package::Portable,
        ERROR_INSUFFICIENT_BUFFER => Package::Store,
        _ => Package::Unknown,
    }
}

struct Apartment;
impl Apartment {
    fn enter(sta: bool) -> windows::core::Result<Self> {
        // SAFETY: Dedicated worker, one balanced WinRT initialization per operation.
        unsafe {
            RoInitialize(if sta { RO_INIT_SINGLETHREADED } else { RO_INIT_MULTITHREADED })?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

fn activation() -> windows::core::Result<bool> {
    let _com = Apartment::enter(false)?;
    let args = AppInstance::GetActivatedEventArgs()?;
    let task: StartupTaskActivatedEventArgs = args.cast()?;
    Ok(task.TaskId()? == TASK_ID)
}

pub fn launch_request() -> Option<Launch> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let kind = package();
    // Read activation once, before opening the desktop or consuming the event loop.
    let startup = kind == Package::Store
        && args.is_empty()
        && std::thread::Builder::new()
            .spawn(activation)
            .ok()
            .and_then(|t| t.join().ok()?.ok())
            .unwrap_or(false);
    launch::windows(&args, kind == Package::Portable, startup)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    Off,
    Registered,
    Enabled,
    UserDisabled,
    PolicyOn,
    PolicyOff,
    Foreign,
    Unknown,
}
impl Login {
    pub fn enabled(self) -> bool {
        matches!(self, Self::Registered | Self::Enabled | Self::PolicyOn)
    }
    pub fn editable(self) -> bool {
        matches!(self, Self::Off | Self::Registered | Self::Enabled)
    }
}
fn task_state(state: State) -> Login {
    match state {
        State::Disabled => Login::Off,
        State::Enabled => Login::Enabled,
        State::DisabledByUser => Login::UserDisabled,
        State::DisabledByPolicy => Login::PolicyOff,
        State::EnabledByPolicy => Login::PolicyOn,
        _ => Login::Unknown,
    }
}

fn store(change: Option<bool>) -> windows::core::Result<Login> {
    let task = StartupTask::GetAsync(&HSTRING::from(TASK_ID))?.join()?;
    match (change, task_state(task.State()?)) {
        (Some(true), Login::Off) => {
            task.RequestEnableAsync()?.join()?;
        }
        (Some(false), Login::Enabled) => task.Disable()?,
        _ => {}
    }
    Ok(task_state(task.State()?))
}

pub fn login(change: Option<bool>) -> Login {
    let kind = package();
    let Ok(_com) = Apartment::enter(kind == Package::Portable) else { return Login::Unknown };
    match kind {
        Package::Store => store(change).unwrap_or_else(|_| store(None).unwrap_or(Login::Unknown)),
        Package::Portable => {
            let (Ok(path), Ok(exe)) = (startup_path(), std::env::current_exe()) else {
                return Login::Unknown;
            };
            portable(&path, &exe, change)
                .unwrap_or_else(|_| portable(&path, &exe, None).unwrap_or(Login::Unknown))
        }
        Package::Unknown => Login::Unknown,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settings {
    Keyboard,
    Startup,
}

pub fn open_settings(which: Settings) -> bool {
    let Ok(_com) = Apartment::enter(true) else { return false };
    let uri = match which {
        Settings::Keyboard => w!("ms-settings:easeofaccess-keyboard"),
        Settings::Startup => w!("ms-settings:startupapps"),
    };
    // SAFETY: Only these two fixed, user-selected URI literals are passed to ShellExecute.
    unsafe { ShellExecuteW(None, w!("open"), uri, None, None, SW_SHOWNORMAL).0 as isize > 32 }
}

fn startup_path() -> windows::core::Result<PathBuf> {
    // SAFETY: Use the current user's known folder. Free the shell-allocated path once.
    unsafe {
        let ptr = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None)?;
        let path = PathBuf::from(OsString::from_wide(ptr.as_wide()));
        CoTaskMemFree(Some(ptr.0.cast()));
        Ok(path.join("SnapperDrop.lnk"))
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}
fn field(buf: &[u16]) -> OsString {
    OsString::from_wide(&buf[..buf.iter().position(|n| *n == 0).unwrap_or(buf.len())])
}

// ShellLink expands 8.3 directory names (notably the runner's TEMP path).
// Expand only the trusted executable path. Do not follow a shortcut's target.
fn executable_path(exe: &Path) -> OsString {
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    let mut expanded = vec![0u16; 32768];
    let path = wide(exe.as_os_str());
    // SAFETY: input is terminated, and the output capacity is expressed in UTF-16 units.
    let count = unsafe { GetLongPathNameW(path.as_ptr(), expanded.as_mut_ptr(), expanded.len() as u32) };
    if count == 0 || count as usize >= expanded.len() {
        return exe.as_os_str().to_owned();
    }
    OsString::from_wide(&expanded[..count as usize])
}

fn link_matches(path: &Path, exe: &Path) -> windows::core::Result<bool> {
    let mut buf = vec![0u16; 32768];
    // SAFETY: STA shell link with owned, terminated input and bounded UTF-16 output.
    // Do not call Resolve. A moved link must remain untouched.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        file.Load(PCWSTR(wide(path.as_os_str()).as_ptr()), STGM_READ)?;
        link.GetDescription(&mut buf)?;
        if field(&buf) != MARKER {
            return Ok(false);
        }
        link.GetArguments(&mut buf)?;
        if field(&buf) != ARG {
            return Ok(false);
        }
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        let target = field(&buf);
        Ok(target == exe.as_os_str() || target == executable_path(exe))
    }
}

fn write_link(path: &Path, exe: &Path, args: &str, marker: &str) -> windows::core::Result<()> {
    // SAFETY: Create only in a private temporary directory. Arguments are never
    // concatenated with the executable path and never run through a shell.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(&executable_path(exe)).as_ptr()))?;
        link.SetArguments(PCWSTR(wide(OsStr::new(args)).as_ptr()))?;
        link.SetDescription(PCWSTR(wide(OsStr::new(marker)).as_ptr()))?;
        let file: IPersistFile = link.cast()?;
        file.Save(PCWSTR(wide(path.as_os_str()).as_ptr()), true)
    }
}

fn portable(path: &Path, exe: &Path, change: Option<bool>) -> io::Result<Login> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if change != Some(true) {
                return Ok(Login::Off);
            }
            let dir = tempfile::tempdir_in(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
            let tmp = dir.path().join("new.lnk");
            write_link(&tmp, exe, ARG, MARKER).map_err(io::Error::other)?;
            if !link_matches(&tmp, exe).unwrap_or(false) {
                return Ok(Login::Unknown);
            }
            // A late-arriving foreign shortcut must never be replaced.
            tempfile::TempPath::try_from_path(tmp)?.persist_noclobber(path).map_err(|e| e.error)?;
            return portable(path, exe, None);
        }
        Err(e) => return Err(e),
    };
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return Ok(Login::Foreign);
    }
    let bytes = fs::read(path)?;
    if !link_matches(path, exe).unwrap_or(false) {
        return Ok(Login::Foreign);
    }
    if change != Some(false) {
        return Ok(Login::Registered);
    }
    // Recheck the contents under a non-replaceable handle before deleting that exact file.
    let mut f = fs::OpenOptions::new()
        .access_mode(DELETE.0 | 0x80000000)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    let mut locked = Vec::new();
    if !f.metadata()?.is_file() || f.metadata()?.len() != bytes.len() as u64 {
        return Ok(Login::Foreign);
    }
    f.read_to_end(&mut locked)?;
    if bytes != locked {
        return Ok(Login::Foreign);
    }
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: The handle stays open until after the call and owns the verified link.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(f.as_raw_handle()),
            FileDispositionInfo,
            (&raw const info).cast(),
            std::mem::size_of_val(&info) as u32,
        )
        .map_err(io::Error::other)?;
    }
    drop(f);
    portable(path, exe, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_accepts_the_shell_expansion_of_a_short_path() {
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let _com = Apartment::enter(true).unwrap();
        let dir = tempfile::Builder::new().prefix("SnapperDrop long path ").tempdir().unwrap();
        let path = dir.path().join("login.lnk");
        let exe = dir.path().join("SnapperDrop.exe");
        fs::write(&exe, b"fixture").unwrap();
        let mut short = vec![0u16; 32768];
        let long = wide(exe.as_os_str());
        // SAFETY: both buffers are live and the output capacity is in UTF-16 units.
        let count = unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) };
        assert!(count > 0 && (count as usize) < short.len());
        let alias = PathBuf::from(field(&short));
        assert_eq!(portable(&path, &alias, Some(true)).unwrap(), Login::Registered);
        assert_eq!(portable(&path, &exe, Some(false)).unwrap(), Login::Off);
    }
    #[test]
    fn startup_link_never_replaces_or_removes_another_target() {
        let _com = Apartment::enter(true).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("SnapperDrop.lnk");
        let exe = dir.path().join("한글 경로 test.exe");
        fs::write(&exe, b"fixture").unwrap();
        assert_eq!(portable(&path, &exe, None).unwrap(), Login::Off);
        assert_eq!(portable(&path, &exe, Some(true)).unwrap(), Login::Registered);
        let original = fs::read(&path).unwrap();
        let moved = dir.path().join("moved.exe");
        for change in [None, Some(true), Some(false)] {
            assert_eq!(portable(&path, &moved, change).unwrap(), Login::Foreign);
            assert_eq!(fs::read(&path).unwrap(), original);
        }
        assert_eq!(portable(&path, &exe, Some(false)).unwrap(), Login::Off);
        for (arg, marker) in [("--capture", MARKER), (ARG, "different")] {
            write_link(&path, &exe, arg, marker).unwrap();
            assert_eq!(portable(&path, &exe, Some(false)).unwrap(), Login::Foreign);
            assert!(path.exists());
        }
        fs::write(&path, b"other").unwrap();
        assert_eq!(portable(&path, &exe, Some(true)).unwrap(), Login::Foreign);
        assert_eq!(fs::read(path).unwrap(), b"other");
    }
    #[test]
    fn windows_disabled_and_policy_states_are_not_mutable() {
        for (s, l) in [
            (State::DisabledByUser, Login::UserDisabled),
            (State::DisabledByPolicy, Login::PolicyOff),
            (State::EnabledByPolicy, Login::PolicyOn),
        ] {
            assert_eq!(task_state(s), l);
            assert!(!l.editable());
        }
    }
}
