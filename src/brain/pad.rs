//! Modelo emocional PAD (Pleasure, Arousal, Dominance) com histerese de 1,5 s.

use serde::{Deserialize, Serialize};

pub const HYSTERESIS_SECONDS: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Emotion {
    Feliz,
    Curioso,
    Travesso,
    Calmo,
    Bravo,
    Triste,
    Neutro,
}

impl Emotion {
    /// Nome canônico usado nas poses do avatar e logs.
    pub fn as_str(self) -> &'static str {
        match self {
            Emotion::Feliz => "Feliz",
            Emotion::Curioso => "Curioso",
            Emotion::Travesso => "Travesso",
            Emotion::Calmo => "Calmo",
            Emotion::Bravo => "Bravo",
            Emotion::Triste => "Triste",
            Emotion::Neutro => "Neutro",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PadState {
    pub pleasure: f32,
    pub arousal: f32,
    pub dominance: f32,
    pub label: Emotion,
}

#[derive(Debug, Clone)]
pub struct PadModel {
    pleasure: f32,
    arousal: f32,
    dominance: f32,
    current_label: Emotion,
    pending_label: Emotion,
    pending_elapsed: f32,
}

impl Default for PadModel {
    fn default() -> Self {
        Self::new()
    }
}

impl PadModel {
    pub fn new() -> Self {
        Self {
            pleasure: 0.55,
            arousal: 0.45,
            dominance: 0.55,
            current_label: Emotion::Neutro,
            pending_label: Emotion::Neutro,
            pending_elapsed: 0.0,
        }
    }

    /// Aplica impulso direto ao PAD (ex.: carinho, cutucada, texto).
    pub fn impulse(&mut self, dp: f32, da: f32, dd: f32) {
        self.pleasure = (self.pleasure + dp).clamp(0.0, 1.0);
        self.arousal = (self.arousal + da).clamp(0.0, 1.0);
        self.dominance = (self.dominance + dd).clamp(0.0, 1.0);
    }

    /// Atualiza PAD com decaimento homeostático, atividade da SNN e histerese emocional.
    pub fn update(&mut self, snn_activity: [f32; 7], dt: f32) {
        let decay = 1.0 - (-dt * 0.25).exp();
        // Homeostase suave rumo ao ponto de equilíbrio (0.55, 0.45, 0.55)
        self.pleasure += (0.55 - self.pleasure) * decay;
        self.arousal += (0.45 - self.arousal) * decay;
        self.dominance += (0.55 - self.dominance) * decay;

        // Influência da SNN: [Feliz, Curioso, Travesso, Bravo, Triste, Assustado, Calmo]
        let pos = snn_activity[0] + snn_activity[1] * 0.6 + snn_activity[6] * 0.4;
        let neg = snn_activity[3] + snn_activity[4] + snn_activity[5] * 0.5;
        let act = snn_activity[1] + snn_activity[2] + snn_activity[3];

        self.pleasure = (self.pleasure + (pos - neg) * dt * 0.35).clamp(0.0, 1.0);
        self.arousal = (self.arousal + (act - snn_activity[6]) * dt * 0.35).clamp(0.0, 1.0);

        let candidate = classify_pad(self.pleasure, self.arousal, self.dominance);
        if candidate == self.current_label {
            self.pending_label = candidate;
            self.pending_elapsed = 0.0;
        } else if candidate == self.pending_label {
            self.pending_elapsed += dt;
            if self.pending_elapsed >= HYSTERESIS_SECONDS {
                self.current_label = candidate;
                self.pending_elapsed = 0.0;
            }
        } else {
            self.pending_label = candidate;
            self.pending_elapsed = dt;
        }
    }

    pub fn snapshot(&self) -> PadState {
        PadState {
            pleasure: (self.pleasure * 1000.0).round() / 1000.0,
            arousal: (self.arousal * 1000.0).round() / 1000.0,
            dominance: (self.dominance * 1000.0).round() / 1000.0,
            label: self.current_label,
        }
    }
}

/// Classifica um ponto (P, A, D) em `[0, 1]^3` em uma das 7 emoções.
pub fn classify_pad(p: f32, a: f32, d: f32) -> Emotion {
    if p >= 0.68 && a >= 0.55 {
        Emotion::Feliz
    } else if p >= 0.58 && a < 0.42 {
        Emotion::Calmo
    } else if p >= 0.50 && a >= 0.58 && d >= 0.55 {
        Emotion::Travesso
    } else if p >= 0.45 && a >= 0.52 {
        Emotion::Curioso
    } else if p <= 0.35 && a >= 0.58 {
        Emotion::Bravo
    } else if p <= 0.38 && a < 0.50 {
        Emotion::Triste
    } else {
        Emotion::Neutro
    }
}
