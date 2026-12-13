//! Motor cognitivo integrado (SNN + PAD + GOAP + CFG + Genome).

use chrono::{Local, Timelike};
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::brain::bayes::{infer_user_availability, UserAvailability, UserStateObservation};
use crate::brain::cfg::CfgSpeaker;
use crate::brain::genome::PersonalityGenome;
use crate::brain::goap::{GoapPlanner, WorldState};
use crate::brain::pad::{Emotion, PadModel, PadState};
use crate::brain::rl::{AutonomousAction, DoubleDqnAgent, STATE_DIM};
use crate::brain::snn::{Snn, N_SENSORY};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingMode {
    Active,
    ModoCasa,
    Sleeping,
}

impl OperatingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            OperatingMode::Active => "active",
            OperatingMode::ModoCasa => "modo_casa",
            OperatingMode::Sleeping => "sleeping",
        }
    }

    pub fn behavior_str(self) -> &'static str {
        match self {
            OperatingMode::Active => "livre",
            OperatingMode::ModoCasa => "livre",
            OperatingMode::Sleeping => "dormir",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionKind {
    Pet,
    Poke,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManualImpulse {
    Carinho,
    Assustar,
    Alimentar,
    Tedio,
    Repreender,
}

#[derive(Debug, Clone)]
pub struct InteractionOutcome {
    pub reply: String,
    pub pad: PadState,
    pub memory_summary: String,
}

pub struct CognitiveEngine {
    pub snn: Snn,
    pub pad: PadModel,
    pub goap: GoapPlanner,
    pub genome: PersonalityGenome,
    pub mode: OperatingMode,
    pub energia: f32,
    pub estimulo: f32,
    pub social: f32,
    pub seguranca: f32,
    pub current_goal: Option<&'static str>,
    pub current_action: Option<&'static str>,
    pub rl: DoubleDqnAgent,
    pub last_rl_action: AutonomousAction,
    pub last_rl_state: [f32; STATE_DIM],
    pub last_availability: UserAvailability,
    rng: StdRng,
    elapsed_s: f64,
}

impl Default for CognitiveEngine {
    fn default() -> Self {
        Self::new(42)
    }
}

impl CognitiveEngine {
    pub fn new(seed: u64) -> Self {
        Self {
            snn: Snn::new(seed),
            pad: PadModel::new(),
            goap: GoapPlanner::new(),
            genome: PersonalityGenome::default(),
            mode: OperatingMode::Active,
            energia: 0.85,
            estimulo: 0.65,
            social: 0.65,
            seguranca: 0.85,
            current_goal: None,
            current_action: None,
            rl: DoubleDqnAgent::new(seed),
            last_rl_action: AutonomousAction::Observar,
            last_rl_state: [0.5; STATE_DIM],
            last_availability: UserAvailability::default(),
            rng: StdRng::seed_from_u64(seed),
            elapsed_s: 0.0,
        }
    }

    pub fn set_mode(&mut self, mode: OperatingMode) {
        self.mode = mode;
    }

    pub fn energy_percent(&self) -> f32 {
        (self.energia * 100.0).clamp(0.0, 100.0)
    }

    /// Avança o cérebro por `dt` segundos.
    pub fn tick(&mut self, dt: f32) {
        let clamped_dt = dt.clamp(0.001, 0.25);
        self.elapsed_s += clamped_dt as f64;

        // Decaimento suave das necessidades
        self.energia = (self.energia - 0.002 * clamped_dt).clamp(0.0, 1.0);
        self.estimulo = (self.estimulo - 0.003 * clamped_dt).clamp(0.0, 1.0);
        self.social = (self.social - 0.003 * clamped_dt).clamp(0.0, 1.0);
        if self.mode == OperatingMode::Sleeping {
            self.energia = (self.energia + 0.025 * clamped_dt).clamp(0.0, 1.0);
        }

        // Montar entradas sensoriais [0..120)
        let mut inputs = [0.0_f32; N_SENSORY];
        inputs[0] = self.energia;
        inputs[1] = self.estimulo;
        inputs[2] = self.social;
        inputs[3] = self.seguranca;
        inputs[4] = self.genome.curiosity;
        inputs[5] = self.genome.mischief;

        self.snn.step(&inputs, clamped_dt);
        self.pad.update(self.snn.emotion_activity(), clamped_dt);

        // Planejamento GOAP simbólico
        let ws = WorldState::from_needs(self.energia, self.estimulo, self.social, self.seguranca);
        if self.energia < 0.35 {
            self.current_goal = Some("descansar");
            self.current_action = self
                .goap
                .plan(&ws, ("cansado", false))
                .and_then(|p| p.first().copied());
        } else if self.social < 0.40 {
            self.current_goal = Some("socializar");
            self.current_action = self
                .goap
                .plan(&ws, ("social_ok", true))
                .and_then(|p| p.first().copied());
        } else if self.estimulo < 0.45 {
            self.current_goal = Some("explorar");
            self.current_action = self
                .goap
                .plan(&ws, ("entediado", false))
                .and_then(|p| p.first().copied());
        } else {
            self.current_goal = None;
            self.current_action = None;
        }
    }

    /// Verifica ciclo circadiano local (23h–05h quando não interagido).
    pub fn evaluate_circadian(&self) -> OperatingMode {
        let hour = Local::now().hour();
        if !(6..23).contains(&hour) {
            OperatingMode::Sleeping
        } else {
            self.mode
        }
    }

    /// Processa interação do usuário (carinho, cutucada ou mensagem de texto).
    pub fn interact(&mut self, kind: InteractionKind, payload: Option<&str>) -> InteractionOutcome {
        match kind {
            InteractionKind::Pet => {
                self.pad.impulse(0.18, 0.08, 0.05);
                self.social = (self.social + 0.22).clamp(0.0, 1.0);
                self.estimulo = (self.estimulo + 0.10).clamp(0.0, 1.0);
                self.snn.inject(&[0, 1, 2, 3, 4], 1.0); // banda Feliz
            }
            InteractionKind::Poke => {
                self.pad.impulse(-0.04, 0.22, -0.05);
                self.estimulo = (self.estimulo + 0.20).clamp(0.0, 1.0);
                self.snn.inject(&[18, 19, 20, 35, 36], 1.0); // banda Curioso/Travesso
            }
            InteractionKind::Text => {
                self.pad.impulse(0.10, 0.12, 0.04);
                self.social = (self.social + 0.18).clamp(0.0, 1.0);
                self.estimulo = (self.estimulo + 0.15).clamp(0.0, 1.0);
                self.snn.inject(&[17, 18, 19, 20], 0.9);
            }
        }

        if self.mode == OperatingMode::Sleeping {
            self.mode = OperatingMode::Active;
        }

        self.tick(0.05);
        let pad_state = self.pad.snapshot();
        let needs = [
            ("energia", self.energia),
            ("estimulo", self.estimulo),
            ("social", self.social),
            ("seguranca", self.seguranca),
        ];
        let reply = CfgSpeaker::reply(pad_state.label, &needs, payload, &mut self.rng);
        let memory_summary = match kind {
            InteractionKind::Pet => "Usuário fez carinho no Leo".to_string(),
            InteractionKind::Poke => "Usuário cutucou o Leo".to_string(),
            InteractionKind::Text => {
                format!("Usuário disse: {}", payload.unwrap_or("").trim())
            }
        };

        InteractionOutcome {
            reply,
            pad: pad_state,
            memory_summary,
        }
    }

    /// Retorna emoção atual no formato esperado pelas poses de `LeoAvatar`.
    pub fn current_emotion(&self) -> Emotion {
        self.pad.snapshot().label
    }

    /// Indica se o Leo está entediado e disponível para produzir na Casa.
    pub fn is_bored(&self, threshold: f32) -> bool {
        self.estimulo <= threshold && self.mode == OperatingMode::Active
    }

    /// Atualiza estímulo e prazer após criar um artefato na Casa.
    pub fn mark_produced(&mut self) {
        self.estimulo = (self.estimulo + 0.35).clamp(0.0, 1.0);
        self.pad.impulse(0.12, 0.08, 0.05);
        self.snn.inject(&[0, 1, 2, 17, 18], 0.9);
        self.tick(0.05);
    }

    /// Aplica feedback explícito do usuário (`Bom (+)` ou `Ruim (-)`) via STDP + PAD + Genoma.
    pub fn apply_feedback(&mut self, positive: bool) -> InteractionOutcome {
        let delta = self.snn.apply_reward(if positive { 1.0 } else { -1.0 });
        if positive {
            self.pad.impulse(0.14, 0.06, 0.04);
            self.social = (self.social + 0.12).clamp(0.0, 1.0);
            self.snn.inject(&[0, 1, 2, 3], 0.8);
        } else {
            self.pad.impulse(-0.14, 0.08, -0.06);
            self.social = (self.social - 0.06).clamp(0.0, 1.0);
            self.snn.inject(&[51, 52, 68, 69], 0.8);
        }
        let mutated = self.genome.mutate(&mut self.rng, self.elapsed_s, 0.15);
        let rl_reward = if positive { 1.0 } else { -1.0 };
        let next_state = self.encode_rl_state(self.last_availability);
        self.rl
            .record_and_learn(self.last_rl_state, self.last_rl_action, rl_reward, next_state);
        self.tick(0.05);

        let pad_state = self.pad.snapshot();
        let needs = [
            ("energia", self.energia),
            ("estimulo", self.estimulo),
            ("social", self.social),
            ("seguranca", self.seguranca),
        ];
        let reply = CfgSpeaker::reply(pad_state.label, &needs, None, &mut self.rng);
        let summary = format!(
            "Feedback {} (STDP Δ={:.4}, genoma_mutou={mutated})",
            if positive { "positivo" } else { "negativo" },
            delta
        );
        InteractionOutcome {
            reply,
            pad: pad_state,
            memory_summary: summary,
        }
    }

    pub fn encode_rl_state(&self, avail: UserAvailability) -> [f32; STATE_DIM] {
        let pad = self.pad.snapshot();
        [
            self.energia,
            self.estimulo,
            self.social,
            self.seguranca,
            pad.pleasure,
            pad.arousal,
            avail.p_focused,
            avail.p_available,
        ]
    }

    /// Atualiza estimativa Bayesiana do usuário e escolhe próxima ação autônoma via Double-DQN.
    pub fn decide_autonomous_step(&mut self, obs: &UserStateObservation) -> AutonomousAction {
        let avail = infer_user_availability(obs);
        self.last_availability = avail;
        let state = self.encode_rl_state(avail);
        let action = self.rl.select_action(&state, &mut self.rng);
        // Recompensa intrínseca leve: evita interromper foco profundo
        let intrinsic = if action == AutonomousAction::Comentar && !avail.should_speak_spontaneously() {
            -0.3
        } else if action == AutonomousAction::Produzir && self.is_bored(0.45) {
            0.4
        } else {
            0.05
        };
        self.rl
            .record_and_learn(self.last_rl_state, self.last_rl_action, intrinsic, state);
        self.last_rl_state = state;
        self.last_rl_action = action;
        action
    }

    /// Injeta impulso manual direto a partir do Monitor Neural.
    pub fn inject_manual_impulse(&mut self, imp: ManualImpulse) -> InteractionOutcome {
        let summary = match imp {
            ManualImpulse::Carinho => {
                self.pad.impulse(0.22, 0.08, 0.06);
                self.social = (self.social + 0.25).clamp(0.0, 1.0);
                self.snn.inject(&[0, 1, 2, 3, 4, 5], 1.2);
                "Impulso manual: Carinho"
            }
            ManualImpulse::Assustar => {
                self.pad.impulse(-0.18, 0.32, -0.22);
                self.seguranca = (self.seguranca - 0.25).clamp(0.0, 1.0);
                self.snn.inject(&[85, 86, 87, 88, 89], 1.4);
                "Impulso manual: Assustar"
            }
            ManualImpulse::Alimentar => {
                self.energia = (self.energia + 0.28).clamp(0.0, 1.0);
                self.pad.impulse(0.14, 0.04, 0.05);
                self.snn.inject(&[102, 103, 104, 105], 1.0);
                "Impulso manual: Alimentar"
            }
            ManualImpulse::Tedio => {
                self.estimulo = 0.15;
                self.pad.impulse(-0.08, -0.15, 0.0);
                self.snn.inject(&[68, 69, 70], 0.7);
                "Impulso manual: Tédio"
            }
            ManualImpulse::Repreender => {
                self.pad.impulse(-0.22, 0.18, -0.15);
                self.social = (self.social - 0.12).clamp(0.0, 1.0);
                self.snn.inject(&[51, 52, 53, 54, 68, 69], 1.1);
                "Impulso manual: Repreender"
            }
        };

        self.tick(0.05);
        let pad_state = self.pad.snapshot();
        let needs = [
            ("energia", self.energia),
            ("estimulo", self.estimulo),
            ("social", self.social),
            ("seguranca", self.seguranca),
        ];
        let reply = CfgSpeaker::reply(pad_state.label, &needs, None, &mut self.rng);
        InteractionOutcome {
            reply,
            pad: pad_state,
            memory_summary: summary.to_string(),
        }
    }
}
