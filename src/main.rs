#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Entry point do executável local `leo.exe` (100% nativo, sem servidor).

fn main() {
    let code = leo::desktop::run_app();
    std::process::exit(code);
}
