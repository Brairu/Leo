//! Rede Neural Espinhante (SNN) de 470 neurônios (120 sensoriais / 250 ocultos / 100 saída)
//! com STDP assimétrico e traço de elegibilidade.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

pub const N_SENSORY: usize = 120;
pub const N_HIDDEN: usize = 250;
pub const N_OUTPUT: usize = 100;
pub const N_TOTAL: usize = N_SENSORY + N_HIDDEN + N_OUTPUT;
pub const ELIG_DECAY: f32 = 0.992;

#[derive(Debug, Clone)]
pub struct Snn {
    v: Vec<f32>,
    spikes: Vec<bool>,
    ext_input: Vec<f32>,
    /// Pesos sinápticos sensor -> hidden (120 x 250)
    w_sh: Vec<f32>,
    /// Pesos sinápticos hidden -> output (250 x 100)
    w_ho: Vec<f32>,
    /// Traço de elegibilidade para sensor -> hidden
    elig_sh: Vec<f32>,
    /// Traço de elegibilidade para hidden -> output
    elig_ho: Vec<f32>,
    /// Traço pré-sináptico
    pre_trace: Vec<f32>,
    /// Traço pós-sináptico
    post_trace: Vec<f32>,
    /// Atividade média das 7 bandas emocionais de saída
    emotion_bands: [f32; 7],
}

impl Snn {
    /// Cria uma nova SNN determinística a partir de `seed`.
    pub fn new(seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut w_sh = Vec::with_capacity(N_SENSORY * N_HIDDEN);
        for _ in 0..(N_SENSORY * N_HIDDEN) {
            let val: f32 = if rng.gen::<f32>() < 0.25 {
                rng.gen_range(0.05..0.35)
            } else {
                0.0
            };
            w_sh.push(val);
        }

        let mut w_ho = Vec::with_capacity(N_HIDDEN * N_OUTPUT);
        for _ in 0..(N_HIDDEN * N_OUTPUT) {
            let val: f32 = if rng.gen::<f32>() < 0.25 {
                rng.gen_range(0.05..0.35)
            } else {
                0.0
            };
            w_ho.push(val);
        }

        Self {
            v: vec![0.0; N_TOTAL],
            spikes: vec![false; N_TOTAL],
            ext_input: vec![0.0; N_SENSORY],
            w_sh,
            w_ho,
            elig_sh: vec![0.0; N_SENSORY * N_HIDDEN],
            elig_ho: vec![0.0; N_HIDDEN * N_OUTPUT],
            pre_trace: vec![0.0; N_SENSORY],
            post_trace: vec![0.0; N_HIDDEN],
            emotion_bands: [0.0; 7],
        }
    }

    /// Injeta estímulo em canais sensoriais `[0..120)`.
    pub fn inject(&mut self, channels: &[usize], value: f32) {
        for &ch in channels {
            if ch < N_SENSORY {
                self.ext_input[ch] = (self.ext_input[ch] + value).clamp(-2.0, 3.0);
            }
        }
    }

    /// Avança um passo da SNN com entrada sensorial `inputs` e passo `dt`.
    pub fn step(&mut self, inputs: &[f32; N_SENSORY], dt: f32) {
        let leak = (-dt * 8.0).exp().clamp(0.5, 0.99);
        let threshold = 0.85_f32;

        // 1. Camada sensorial
        for i in 0..N_SENSORY {
            let drive = inputs[i] + self.ext_input[i];
            self.ext_input[i] *= 0.65;
            self.v[i] = self.v[i] * leak + drive * 0.45;
            if self.v[i] >= threshold {
                self.spikes[i] = true;
                self.v[i] = 0.0;
                self.pre_trace[i] = (self.pre_trace[i] + 1.0).min(2.0);
            } else {
                self.spikes[i] = false;
                self.pre_trace[i] *= ELIG_DECAY;
            }
        }

        // 2. Camada oculta
        for h in 0..N_HIDDEN {
            let mut syn = 0.0_f32;
            for s in 0..N_SENSORY {
                if self.spikes[s] {
                    syn += self.w_sh[s * N_HIDDEN + h];
                }
            }
            let idx = N_SENSORY + h;
            self.v[idx] = self.v[idx] * leak + syn * 0.55;
            if self.v[idx] >= threshold {
                self.spikes[idx] = true;
                self.v[idx] = 0.0;
                self.post_trace[h] = (self.post_trace[h] + 1.0).min(2.0);
            } else {
                self.spikes[idx] = false;
                self.post_trace[h] *= ELIG_DECAY;
            }
        }

        // 3. STDP assimétrico (LTP quando pós dispara após pré; LTD quando pré dispara após pós)
        let lr_ltp = 0.002_f32;
        let lr_ltd = 0.0012_f32;
        for s in 0..N_SENSORY {
            let s_spiked = self.spikes[s];
            let pre = self.pre_trace[s];
            if !s_spiked && pre < 0.01 {
                continue;
            }
            let row = s * N_HIDDEN;
            for h in 0..N_HIDDEN {
                let idx = row + h;
                self.elig_sh[idx] *= ELIG_DECAY;
                if self.spikes[N_SENSORY + h] && pre > 0.01 {
                    let dw = lr_ltp * pre;
                    self.elig_sh[idx] += dw;
                    self.w_sh[idx] = (self.w_sh[idx] + dw).clamp(0.0, 1.0);
                } else if s_spiked && self.post_trace[h] > 0.01 {
                    let dw = -lr_ltd * self.post_trace[h];
                    self.elig_sh[idx] += dw;
                    self.w_sh[idx] = (self.w_sh[idx] + dw).clamp(0.0, 1.0);
                }
            }
        }

        // 4. Camada de saída (100 neurônios em 7 bandas emocionais)
        let mut band_sums = [0.0_f32; 7];
        for o in 0..N_OUTPUT {
            let mut syn = 0.0_f32;
            for h in 0..N_HIDDEN {
                if self.spikes[N_SENSORY + h] {
                    syn += self.w_ho[h * N_OUTPUT + o];
                }
            }
            let idx = N_SENSORY + N_HIDDEN + o;
            self.v[idx] = self.v[idx] * leak + syn * 0.6;
            if self.v[idx] >= threshold {
                self.spikes[idx] = true;
                self.v[idx] = 0.0;
            } else {
                self.spikes[idx] = false;
            }
            let band = (o * 7) / N_OUTPUT;
            band_sums[band] += if self.spikes[idx] { 1.0 } else { self.v[idx].max(0.0) * 0.3 };

            // Atualiza traço de elegibilidade hidden -> output
            let o_spiked = self.spikes[idx];
            for h in 0..N_HIDDEN {
                let e_idx = h * N_OUTPUT + o;
                self.elig_ho[e_idx] *= ELIG_DECAY;
                if self.spikes[N_SENSORY + h] && o_spiked {
                    self.elig_ho[e_idx] = (self.elig_ho[e_idx] + 0.05).min(1.0);
                } else if self.post_trace[h] > 0.05 && o_spiked {
                    self.elig_ho[e_idx] = (self.elig_ho[e_idx] + 0.015 * self.post_trace[h]).min(1.0);
                }
            }
        }

        for b in 0..7 {
            let norm = (band_sums[b] / 14.0).clamp(0.0, 1.0);
            self.emotion_bands[b] = self.emotion_bands[b] * 0.8 + norm * 0.2;
        }
    }

    /// Retorna atividade das 7 bandas emocionais:
    /// [Feliz, Curioso, Travesso, Bravo, Triste, Medo/Assustado, Calmo].
    pub fn emotion_activity(&self) -> [f32; 7] {
        self.emotion_bands
    }

    /// Aplica recompensa/punição aos traços de elegibilidade STDP (`reward` em `[-1.0, 1.0]`).
    /// Retorna a magnitude total das alterações aplicadas aos pesos.
    pub fn apply_reward(&mut self, reward: f32) -> f32 {
        let r = reward.clamp(-1.0, 1.0);
        let lr = 0.03_f32;
        let mut total_delta = 0.0_f32;
        for i in 0..self.w_sh.len() {
            let e = self.elig_sh[i];
            if e.abs() > 1e-5 {
                let prev = self.w_sh[i];
                let next = (prev + r * lr * e).clamp(0.0, 1.0);
                self.w_sh[i] = next;
                total_delta += (next - prev).abs();
            }
        }
        for i in 0..self.w_ho.len() {
            let e = self.elig_ho[i];
            if e.abs() > 1e-5 {
                let prev = self.w_ho[i];
                let next = (prev + r * lr * e).clamp(0.0, 1.0);
                self.w_ho[i] = next;
                total_delta += (next - prev).abs();
            }
        }
        total_delta
    }

    /// Acesso somente-leitura aos pesos sensor->hidden para testes de reprodutibilidade/STDP.
    pub fn weights_sh(&self) -> &[f32] {
        &self.w_sh
    }

    /// Acesso somente-leitura aos pesos hidden->output.
    pub fn weights_ho(&self) -> &[f32] {
        &self.w_ho
    }

    /// Serializa pesos `w_sh` e `w_ho` em formato binário compacto (`LSNN` + versão + f32 little-endian).
    pub fn export_weights_bytes(&self) -> Vec<u8> {
        let total_floats = self.w_sh.len() + self.w_ho.len();
        let mut out = Vec::with_capacity(8 + total_floats * 4);
        out.extend_from_slice(b"LSNN");
        out.extend_from_slice(&1u32.to_le_bytes());
        for &w in &self.w_sh {
            out.extend_from_slice(&w.to_le_bytes());
        }
        for &w in &self.w_ho {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out
    }

    /// Restaura pesos sinápticos a partir de bytes gerados por `export_weights_bytes`.
    pub fn import_weights_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let expected_len = 8 + (self.w_sh.len() + self.w_ho.len()) * 4;
        if bytes.len() != expected_len {
            return Err(format!(
                "Tamanho inválido de pesos SNN: {} (esperado {expected_len})",
                bytes.len()
            ));
        }
        if &bytes[..4] != b"LSNN" {
            return Err("Cabeçalho inválido de pesos SNN".to_string());
        }
        let ver = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if ver != 1 {
            return Err(format!("Versão SNN não suportada: {ver}"));
        }

        let mut offset = 8usize;
        for slot in &mut self.w_sh {
            let val = f32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]);
            if !val.is_finite() {
                return Err("Peso sináptico não finito detectado em w_sh".to_string());
            }
            *slot = val.clamp(0.0, 1.0);
            offset += 4;
        }
        for slot in &mut self.w_ho {
            let val = f32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]);
            if !val.is_finite() {
                return Err("Peso sináptico não finito detectado em w_ho".to_string());
            }
            *slot = val.clamp(0.0, 1.0);
            offset += 4;
        }
        Ok(())
    }

    /// Potenciais e spikes da camada sensorial (120 neurônios) para o Monitor Neural.
    pub fn v_inputs(&self) -> &[f32] {
        &self.v[..N_SENSORY]
    }

    pub fn spikes_inputs(&self) -> &[bool] {
        &self.spikes[..N_SENSORY]
    }

    /// Potenciais e spikes da camada oculta / interneurônios (250 neurônios).
    pub fn v_inters(&self) -> &[f32] {
        &self.v[N_SENSORY..(N_SENSORY + N_HIDDEN)]
    }

    pub fn spikes_inters(&self) -> &[bool] {
        &self.spikes[N_SENSORY..(N_SENSORY + N_HIDDEN)]
    }

    /// Potenciais e spikes da camada de saída (100 neurônios).
    pub fn v_outputs(&self) -> &[f32] {
        &self.v[(N_SENSORY + N_HIDDEN)..N_TOTAL]
    }

    pub fn spikes_outputs(&self) -> &[bool] {
        &self.spikes[(N_SENSORY + N_HIDDEN)..N_TOTAL]
    }

    /// Nome da banda emocional predominante na saída da SNN.
    pub fn dominant_output_state(&self) -> &'static str {
        const LABELS: [&str; 7] = [
            "Feliz",
            "Curioso",
            "Travesso",
            "Bravo",
            "Triste",
            "Assustado",
            "Calmo",
        ];
        let mut best_idx = 6usize;
        let mut best_val = -1.0_f32;
        for (idx, &val) in self.emotion_bands.iter().enumerate() {
            if val > best_val {
                best_val = val;
                best_idx = idx;
            }
        }
        LABELS[best_idx]
    }
}
