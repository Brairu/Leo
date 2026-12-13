//! Rede Bayesiana simples para estimar estado cognitivo e disponibilidade do usuário
//! (`Focado`, `Frustrado`, `Disponível`) antes de falas espontâneas do Leo.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default)]
pub struct UserStateObservation {
    pub coding_or_writing: bool,
    pub entertainment: bool,
    pub idle_secs: f32,
    pub window_switches_per_min: f32,
    pub recent_ocr_errors: u32,
    pub music_playing: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct UserAvailability {
    pub p_focused: f32,
    pub p_frustrated: f32,
    pub p_available: f32,
}

impl Default for UserAvailability {
    fn default() -> Self {
        Self {
            p_focused: 0.34,
            p_frustrated: 0.10,
            p_available: 0.56,
        }
    }
}

impl UserAvailability {
    /// Decide se o Leo pode falar espontaneamente sem atrapalhar foco profundo.
    pub fn should_speak_spontaneously(&self) -> bool {
        self.p_available >= 0.40 || self.p_frustrated >= 0.60
    }
}

/// Calcula probabilidades posteriores normalizadas via Teorema de Bayes.
pub fn infer_user_availability(obs: &UserStateObservation) -> UserAvailability {
    // Priors base: Focado=0.40, Frustrado=0.10, Disponivel=0.50
    let mut l_focus = 0.40_f32;
    let mut l_frust = 0.10_f32;
    let mut l_avail = 0.50_f32;

    if obs.coding_or_writing {
        l_focus *= 2.4;
        l_frust *= 1.4;
        l_avail *= 0.45;
    } else if obs.entertainment {
        l_focus *= 0.5;
        l_frust *= 0.4;
        l_avail *= 1.8;
    }

    if obs.idle_secs >= 15.0 {
        l_focus *= 0.45;
        l_frust *= 0.7;
        l_avail *= 2.1;
    } else {
        l_focus *= 1.3;
        l_avail *= 0.85;
    }

    if obs.window_switches_per_min >= 8.0 {
        l_focus *= 0.65;
        l_frust *= 1.9;
        l_avail *= 1.1;
    }

    if obs.recent_ocr_errors > 0 {
        l_frust *= 3.8;
        l_focus *= 0.8;
        l_avail *= 0.6;
    }

    if obs.music_playing {
        l_focus *= 1.15;
        l_avail *= 1.20;
    }

    let sum = (l_focus + l_frust + l_avail).max(1e-6);
    UserAvailability {
        p_focused: (l_focus / sum).clamp(0.0, 1.0),
        p_frustrated: (l_frust / sum).clamp(0.0, 1.0),
        p_available: (l_avail / sum).clamp(0.0, 1.0),
    }
}
