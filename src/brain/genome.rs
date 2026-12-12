//! Genoma de personalidade evolutivo (Curiosidade, Travessura, Empatia, Resiliência).

use rand::Rng;
use serde::{Deserialize, Serialize};

pub const DEFAULT_COOLDOWN_S: f64 = 60.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalityGenome {
    pub curiosity: f32,
    pub mischief: f32,
    pub empathy: f32,
    pub resilience: f32,
    pub generation: u64,
    #[serde(skip)]
    last_mutation_s: Option<f64>,
}

impl Default for PersonalityGenome {
    fn default() -> Self {
        Self::new(0.5, 0.5, 0.5, 0.5, 0)
    }
}

impl PersonalityGenome {
    pub fn new(
        curiosity: f32,
        mischief: f32,
        empathy: f32,
        resilience: f32,
        generation: u64,
    ) -> Self {
        Self {
            curiosity: curiosity.clamp(0.0, 1.0),
            mischief: mischief.clamp(0.0, 1.0),
            empathy: empathy.clamp(0.0, 1.0),
            resilience: resilience.clamp(0.0, 1.0),
            generation,
            last_mutation_s: None,
        }
    }

    /// Aplica mutação de até `±max_delta` respeitando cooldown de 60 s.
    pub fn mutate<R: Rng + ?Sized>(&mut self, rng: &mut R, now_s: f64, max_delta: f32) -> bool {
        if let Some(prev) = self.last_mutation_s {
            if (now_s - prev) < DEFAULT_COOLDOWN_S {
                return false;
            }
        }

        let bound = max_delta.abs();
        self.curiosity = (self.curiosity + rng.gen_range(-bound..=bound)).clamp(0.0, 1.0);
        self.mischief = (self.mischief + rng.gen_range(-bound..=bound)).clamp(0.0, 1.0);
        self.empathy = (self.empathy + rng.gen_range(-bound..=bound)).clamp(0.0, 1.0);
        self.resilience = (self.resilience + rng.gen_range(-bound..=bound)).clamp(0.0, 1.0);
        self.generation += 1;
        self.last_mutation_s = Some(now_s);
        true
    }
}
