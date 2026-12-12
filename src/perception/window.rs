//! Categorização pura de atividade de janela sem persistir títulos brutos.

const RULES: &[(&str, &[&str])] = &[
    ("coding", &["vscode", "code", "pycharm", "intellij", "neovim", "vim", "cursor", "git", "rust", "cargo"]),
    ("terminal", &["powershell", "pwsh", "cmd", "terminal", "wt", "bash", "zsh", "alacritty"]),
    ("browser", &["chrome", "firefox", "edge", "brave", "opera", "safari", "vivaldi"]),
    ("media", &["spotify", "vlc", "mpv", "youtube music", "foobar", "deezer", "tidal"]),
    ("docs", &["word", "excel", "powerpoint", "notion", "obsidian", "libreoffice", "acrobat", "pdf"]),
    ("chat", &["slack", "teams", "zoom", "meet", "discord", "telegram", "whatsapp"]),
    ("gaming", &["steam", "epic games", "minecraft", "roblox", "valorant", "league of legends"]),
];

/// Converte nome do processo e título transitório em categoria segura.
pub fn categorize_activity(app_name: &str, window_title: &str) -> &'static str {
    let haystack = format!("{app_name} {window_title}").to_lowercase();
    if haystack.trim().is_empty() {
        return "idle";
    }
    for &(category, keywords) in RULES {
        if keywords.iter().any(|kw| haystack.contains(kw)) {
            return category;
        }
    }
    "idle"
}
