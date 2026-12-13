//! Aprendizado por Reforço leve em CPU (MLP compacta 8->16->16->5 com Double-DQN).
//! Escolhe ações autônomas do Leo em < 0.1 ms sem GPU.

use std::collections::VecDeque;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

pub const STATE_DIM: usize = 8;
pub const H1_DIM: usize = 16;
pub const H2_DIM: usize = 16;
pub const ACTION_DIM: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutonomousAction {
    Observar = 0,
    Patrulhar = 1,
    Pousar = 2,
    Comentar = 3,
    Produzir = 4,
}

impl AutonomousAction {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Observar,
            1 => Self::Patrulhar,
            2 => Self::Pousar,
            3 => Self::Comentar,
            _ => Self::Produzir,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Observar => "observar",
            Self::Patrulhar => "patrulhar",
            Self::Pousar => "pousar",
            Self::Comentar => "comentar",
            Self::Produzir => "produzir",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactMlp {
    w1: Vec<f32>, // 8 x 16
    b1: Vec<f32>, // 16
    w2: Vec<f32>, // 16 x 16
    b2: Vec<f32>, // 16
    w3: Vec<f32>, // 16 x 5
    b3: Vec<f32>, // 5
}

impl CompactMlp {
    pub fn new(seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let init = |n: usize, scale: f32, r: &mut StdRng| -> Vec<f32> {
            (0..n).map(|_| r.gen_range(-scale..scale)).collect()
        };
        Self {
            w1: init(STATE_DIM * H1_DIM, 0.25, &mut rng),
            b1: vec![0.0; H1_DIM],
            w2: init(H1_DIM * H2_DIM, 0.22, &mut rng),
            b2: vec![0.0; H2_DIM],
            w3: init(H2_DIM * ACTION_DIM, 0.20, &mut rng),
            b3: vec![0.0; ACTION_DIM],
        }
    }

    fn forward_with_cache(&self, s: &[f32; STATE_DIM]) -> ([f32; H1_DIM], [f32; H2_DIM], [f32; ACTION_DIM]) {
        let mut h1 = [0.0_f32; H1_DIM];
        for j in 0..H1_DIM {
            let mut sum = self.b1[j];
            for (i, &sv) in s.iter().enumerate() {
                sum += sv * self.w1[i * H1_DIM + j];
            }
            h1[j] = sum.max(0.0);
        }

        let mut h2 = [0.0_f32; H2_DIM];
        for j in 0..H2_DIM {
            let mut sum = self.b2[j];
            for (i, &hv) in h1.iter().enumerate() {
                sum += hv * self.w2[i * H2_DIM + j];
            }
            h2[j] = sum.max(0.0);
        }

        let mut out = [0.0_f32; ACTION_DIM];
        for k in 0..ACTION_DIM {
            let mut sum = self.b3[k];
            for (i, &hv) in h2.iter().enumerate() {
                sum += hv * self.w3[i * ACTION_DIM + k];
            }
            out[k] = sum;
        }
        (h1, h2, out)
    }

    pub fn forward(&self, state: &[f32; STATE_DIM]) -> [f32; ACTION_DIM] {
        self.forward_with_cache(state).2
    }

    /// Executa um passo de gradiente (MSE sobre o Q-value da ação escolhida).
    pub fn train_step(&mut self, state: &[f32; STATE_DIM], action: usize, target_q: f32, lr: f32) {
        let act = action.min(ACTION_DIM - 1);
        let (h1, h2, out) = self.forward_with_cache(state);
        let err = (out[act] - target_q).clamp(-2.0, 2.0);

        // Gradiente na camada de saída (apenas o neurônio da ação)
        let mut d_h2 = [0.0_f32; H2_DIM];
        for (i, &hv) in h2.iter().enumerate() {
            let w_idx = i * ACTION_DIM + act;
            d_h2[i] = err * self.w3[w_idx];
            self.w3[w_idx] = (self.w3[w_idx] - lr * err * hv).clamp(-4.0, 4.0);
        }
        self.b3[act] = (self.b3[act] - lr * err).clamp(-4.0, 4.0);

        // Backprop camada oculta 2 (ReLU)
        let mut d_h1 = [0.0_f32; H1_DIM];
        for j in 0..H2_DIM {
            if h2[j] <= 0.0 {
                continue;
            }
            let dj = d_h2[j];
            for (i, &hv1) in h1.iter().enumerate() {
                let w_idx = i * H2_DIM + j;
                d_h1[i] += dj * self.w2[w_idx];
                self.w2[w_idx] = (self.w2[w_idx] - lr * dj * hv1).clamp(-4.0, 4.0);
            }
            self.b2[j] = (self.b2[j] - lr * dj).clamp(-4.0, 4.0);
        }

        // Backprop camada oculta 1 (ReLU)
        for j in 0..H1_DIM {
            if h1[j] <= 0.0 {
                continue;
            }
            let dj = d_h1[j];
            for (i, &sv) in state.iter().enumerate() {
                let w_idx = i * H1_DIM + j;
                self.w1[w_idx] = (self.w1[w_idx] - lr * dj * sv).clamp(-4.0, 4.0);
            }
            self.b1[j] = (self.b1[j] - lr * dj).clamp(-4.0, 4.0);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transition {
    pub state: [f32; STATE_DIM],
    pub action: usize,
    pub reward: f32,
    pub next_state: [f32; STATE_DIM],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoubleDqnAgent {
    online: CompactMlp,
    target: CompactMlp,
    replay: VecDeque<Transition>,
    pub epsilon: f32,
    pub updates: u64,
}

impl Default for DoubleDqnAgent {
    fn default() -> Self {
        Self::new(42)
    }
}

impl DoubleDqnAgent {
    pub fn new(seed: u64) -> Self {
        let online = CompactMlp::new(seed);
        let target = online.clone();
        Self {
            online,
            target,
            replay: VecDeque::with_capacity(128),
            epsilon: 0.15,
            updates: 0,
        }
    }

    pub fn select_action(&self, state: &[f32; STATE_DIM], rng: &mut StdRng) -> AutonomousAction {
        if rng.gen::<f32>() < self.epsilon {
            return AutonomousAction::from_index(rng.gen_range(0..ACTION_DIM));
        }
        let q = self.online.forward(state);
        let mut best_idx = 0usize;
        let mut best_q = q[0];
        for (idx, &val) in q.iter().enumerate().skip(1) {
            if val > best_q {
                best_q = val;
                best_idx = idx;
            }
        }
        AutonomousAction::from_index(best_idx)
    }

    pub fn record_and_learn(
        &mut self,
        state: [f32; STATE_DIM],
        action: AutonomousAction,
        reward: f32,
        next_state: [f32; STATE_DIM],
    ) {
        if self.replay.len() >= 128 {
            self.replay.pop_front();
        }
        self.replay.push_back(Transition {
            state,
            action: action as usize,
            reward: reward.clamp(-2.0, 2.0),
            next_state,
        });

        // Double-DQN: argmax na rede online, valor avaliado na rede target
        let gamma = 0.90_f32;
        let lr = 0.02_f32;
        let online_next = self.online.forward(&next_state);
        let best_next = online_next
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0);
        let target_next = self.target.forward(&next_state)[best_next];
        let td_target = reward.clamp(-2.0, 2.0) + gamma * target_next;

        self.online.train_step(&state, action as usize, td_target, lr);
        self.updates += 1;
        if self.updates.is_multiple_of(20) {
            self.sync_target();
        }
        self.epsilon = (self.epsilon * 0.995).max(0.05);
    }

    pub fn sync_target(&mut self) {
        self.target = self.online.clone();
    }

    pub fn q_values(&self, state: &[f32; STATE_DIM]) -> [f32; ACTION_DIM] {
        self.online.forward(state)
    }
}
