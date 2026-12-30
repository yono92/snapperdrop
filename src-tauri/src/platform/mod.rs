pub mod capture;
pub mod desktop;
pub mod drag;
pub mod window;
#[cfg(all(windows, target_arch = "x86_64"))]
pub mod update;
#[cfg(target_os = "linux")]
pub mod portal;
#[cfg(target_os = "linux")]
pub mod shortcuts;
