//! Host desktop nativo (Windows Win32).

#[cfg(windows)]
pub mod ball_win;
#[cfg(windows)]
pub mod media_win;
#[cfg(windows)]
pub mod monitor_win;
#[cfg(windows)]
pub mod vision_win;
#[cfg(windows)]
pub mod win32;

#[cfg(windows)]
pub use win32::run_app;

#[cfg(not(windows))]
pub fn run_app() -> i32 {
    eprintln!("Leo desktop nativo atualmente suporta Windows (Win32).");
    1
}
