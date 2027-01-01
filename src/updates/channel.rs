//! The asset name is also the signature domain. Keep Windows v1 byte-for-byte compatible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Channel {
    pub id: &'static str,
    pub stem: &'static str,
}

impl Channel {
    pub const WINDOWS: Self = Self { id: "windows-x64", stem: "SnapperDrop-Windows-x64" };
    pub const LINUX: Self = Self { id: "linux-x64", stem: "SnapperDrop-Linux-x64" };
    pub const MAC_ARM: Self = Self { id: "macos-arm64", stem: "SnapperDrop-macOS-arm64" };
    pub const MAC_INTEL: Self = Self { id: "macos-x64", stem: "SnapperDrop-macOS-x64" };

    pub const fn native() -> Self {
        match () {
            _ if cfg!(windows) => Self::WINDOWS,
            _ if cfg!(all(target_os = "macos", target_arch = "aarch64")) => Self::MAC_ARM,
            _ if cfg!(all(target_os = "macos", target_arch = "x86_64")) => Self::MAC_INTEL,
            _ if cfg!(all(target_os = "linux", target_arch = "x86_64")) => Self::LINUX,
            _ => Self { id: "", stem: "" },
        }
    }

    pub fn message(self, version: &str, size: usize, zip: &str, exe: &str) -> String {
        format!("{}-v1\n{version}\n{size}\n{zip}\n{exe}", self.stem)
    }
}
