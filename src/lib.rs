//! Local video processing shared by the desktop and command-line applications.
pub mod batch;
pub mod media;
pub mod profiles;
pub mod source;
pub mod system;
pub mod watch;
#[cfg(all(windows, feature = "desktop"))]
pub mod windows_bin;
