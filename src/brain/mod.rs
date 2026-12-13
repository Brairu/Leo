//! Núcleo cognitivo do Leo (SNN, PAD, GOAP, CFG, Genoma, Contexto, LLM e Engine).

pub mod bayes;
pub mod cfg;
pub mod context;
pub mod engine;
pub mod facts;
pub mod genome;
pub mod goap;
pub mod llm;
pub mod pad;
pub mod rl;
pub mod snn;

pub use bayes::{infer_user_availability, UserAvailability, UserStateObservation};
pub use context::FullCognitiveContext;
pub use engine::{
    CognitiveEngine, InteractionKind, InteractionOutcome, ManualImpulse, OperatingMode,
};
pub use facts::{extract_facts_pt, FactTriple};
pub use genome::PersonalityGenome;
pub use rl::{AutonomousAction, DoubleDqnAgent};
pub use llm::{
    default_gguf_dir, generate_reply, list_ollama_models, scan_gguf_models, LlmBackendKind,
    LlmConfig, LlmResponse,
};
pub use pad::Emotion;
