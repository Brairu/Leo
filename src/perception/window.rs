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

/// Superfície de pouso calculada sobre a borda superior (barra de título) de uma janela.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerchSurface {
    pub y: f32,
    pub min_x: f32,
    pub max_x: f32,
}

/// Calcula se o Leo pode pousar e caminhar sobre a borda superior de `win_rect = (left, top, right, bottom)`.
pub fn compute_window_perch(
    win_rect: (i32, i32, i32, i32),
    work_area: (i32, i32, i32, i32),
    avatar_w: i32,
    avatar_h: i32,
) -> Option<PerchSurface> {
    let (wl, wt, wr, wb) = win_rect;
    let (al, at, ar, ab) = work_area;
    let win_w = wr - wl;
    let win_h = wb - wt;
    if win_w < avatar_w + 48 || win_h < 60 {
        return None;
    }

    let y = (wt - avatar_h + 22) as f32;
    if y < at as f32 || wt >= ab - 40 {
        return None;
    }

    let min_x = wl.max(al) as f32;
    let max_x = (wr - avatar_w).min(ar - avatar_w) as f32;
    if max_x - min_x < 20.0 {
        return None;
    }

    Some(PerchSurface { y, min_x, max_x })
}
