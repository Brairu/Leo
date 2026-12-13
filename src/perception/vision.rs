//! Configuração e lógica pura de Visão Computacional (quadrado de visão,
//! troca de interesse por ticks e cálculo de mudança visual), sem dependência Win32.

use serde::{Deserialize, Serialize};

use crate::perception::attention::TextRegion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VisionFocusMode {
    #[default]
    AutoSwitch,
    FollowCursor,
    WindowCenter,
}

impl VisionFocusMode {
    pub fn label(self) -> &'static str {
        match self {
            VisionFocusMode::AutoSwitch => "Automático (alterna por ticks)",
            VisionFocusMode::FollowCursor => "Seguir Cursor",
            VisionFocusMode::WindowCenter => "Centro da Janela Ativa",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionConfig {
    pub enabled: bool,
    pub square_size: u32,
    pub interest_switch_ticks: u32,
    pub focus_mode: VisionFocusMode,
}

impl Default for VisionConfig {
    fn default() -> Self {
        Self {
            enabled: false, // Opt-in desligado por padrão (privacidade)
            square_size: 320,
            interest_switch_ticks: 90,
            focus_mode: VisionFocusMode::AutoSwitch,
        }
    }
}

impl VisionConfig {
    pub fn normalized(mut self) -> Self {
        self.square_size = self.square_size.clamp(120, 640);
        self.interest_switch_ticks = self.interest_switch_ticks.clamp(10, 600);
        self
    }
}

#[derive(Debug, Clone)]
pub struct VisionSnapshot {
    pub crop_rgba: Vec<u8>,
    pub crop_w: u32,
    pub crop_h: u32,
    pub screen_rect: (i32, i32, u32, u32),
    pub focus_label: String,
    pub change_score: f32,
    pub ocr_text: String,
    pub redactions: usize,
    pub ocr_engine: String,
    pub latency_ms: u64,
    pub app_category: String,
    pub blocked_by_privacy: bool,
    pub regions: Vec<TextRegion>,
    pub prediction_error: f32,
    pub anomaly: Option<String>,
}

impl Default for VisionSnapshot {
    fn default() -> Self {
        Self {
            crop_rgba: Vec::new(),
            crop_w: 0,
            crop_h: 0,
            screen_rect: (0, 0, 0, 0),
            focus_label: "Aguardando".to_string(),
            change_score: 0.0,
            ocr_text: String::new(),
            redactions: 0,
            ocr_engine: "Windows.Media.Ocr".to_string(),
            latency_ms: 0,
            app_category: "idle".to_string(),
            blocked_by_privacy: false,
            regions: Vec::new(),
            prediction_error: 0.0,
            anomaly: None,
        }
    }
}

/// Calcula o quadrado `(x, y, size, size)` de captura e o rótulo do ponto de interesse.
pub fn compute_interest_rect(
    mode: VisionFocusMode,
    slot_index: usize,
    square_size: u32,
    cursor: (i32, i32),
    window_rect: Option<(i32, i32, i32, i32)>,
    screen_rect: (i32, i32, i32, i32),
) -> ((i32, i32, u32, u32), &'static str) {
    let size = square_size.clamp(120, 640);
    let half = (size / 2) as i32;

    let (win_l, win_t, win_r, win_b) = window_rect.unwrap_or(screen_rect);
    let win_w = (win_r - win_l).max(1);
    let win_h = (win_b - win_t).max(1);

    let (cx, cy, label) = match mode {
        VisionFocusMode::FollowCursor => (cursor.0, cursor.1, "Cursor"),
        VisionFocusMode::WindowCenter => {
            (win_l + win_w / 2, win_t + win_h / 2, "Centro da Janela")
        }
        VisionFocusMode::AutoSwitch => match slot_index % 5 {
            0 => (cursor.0, cursor.1, "Cursor"),
            1 => (win_l + win_w / 2, win_t + win_h / 2, "Centro da Janela"),
            2 => (win_l + win_w / 4, win_t + win_h / 3, "Leitura Superior Esq."),
            3 => (win_l + (win_w * 3) / 4, win_t + win_h / 3, "Leitura Superior Dir."),
            _ => (win_l + win_w / 2, win_t + (win_h * 3) / 4, "Rodapé / Saída"),
        },
    };

    let (sl, st, sr, sb) = screen_rect;
    let max_x = (sr - size as i32).max(sl);
    let max_y = (sb - size as i32).max(st);
    let x = (cx - half).clamp(sl, max_x);
    let y = (cy - half).clamp(st, max_y);

    ((x, y, size, size), label)
}

/// Calcula score normalizado `[0.0, 1.0]` de mudança entre dois buffers RGBA do mesmo tamanho.
pub fn compute_change_score(prev_rgba: &[u8], curr_rgba: &[u8]) -> f32 {
    if prev_rgba.len() != curr_rgba.len() || prev_rgba.is_empty() {
        return 1.0;
    }
    let mut diff_sum: u64 = 0;
    let mut samples: u64 = 0;
    // Amostragem de 4 em 4 pixels para custo sub-milissegundo
    for idx in (0..curr_rgba.len()).step_by(16) {
        let dr = (curr_rgba[idx] as i32 - prev_rgba[idx] as i32).unsigned_abs() as u64;
        let dg = (curr_rgba[idx + 1] as i32 - prev_rgba[idx + 1] as i32).unsigned_abs() as u64;
        let db = (curr_rgba[idx + 2] as i32 - prev_rgba[idx + 2] as i32).unsigned_abs() as u64;
        diff_sum += (dr + dg + db) / 3;
        samples += 1;
    }
    if samples == 0 {
        return 0.0;
    }
    let mean = diff_sum as f32 / (samples as f32 * 255.0);
    (mean * 4.0).clamp(0.0, 1.0)
}
