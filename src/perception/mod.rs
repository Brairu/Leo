//! Módulo de percepção, privacidade e visão do Leo v2.

pub mod privacy;
pub mod vision;
pub mod window;

pub use privacy::{contains_credentials, redact_text, PrivacyGuard, REDACTED};
pub use vision::{
    compute_change_score, compute_interest_rect, VisionConfig, VisionFocusMode, VisionSnapshot,
};
pub use window::categorize_activity;
