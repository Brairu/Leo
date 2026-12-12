//! Núcleo cognitivo do Leo v2 (SNN, PAD, GOAP, CFG, Genoma, Contexto, LLM e Engine).

pub mod cfg;
pub mod context;
pub mod engine;
pub mod genome;
pub mod goap;
pub mod llm;
pub mod pad;
pub mod snn;

pub use context::FullCognitiveContext;
pub use engine::{
    CognitiveEngine, InteractionKind, InteractionOutcome, ManualImpulse, OperatingMode,
};
pub use genome::PersonalityGenome;
pub use llm::{
    default_gguf_dir, generate_reply, list_ollama_models, scan_gguf_models, LlmBackendKind,
    LlmConfig, LlmResponse,
};
pub use pad::Emotion;
