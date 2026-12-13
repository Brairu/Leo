//! Módulo de autonomia e espaço de produção ("Casa" do Leo).

pub mod assistant;
pub mod workspace;

pub use assistant::{execute_confirmed, validate_and_describe, AssistantProposal, AUTHORIZED_APPS};
pub use workspace::{
    generate_offline_artifact, list_home_files, parse_ai_artifact, sanitize_filename,
    write_sandboxed_file, ProducedFile, WorkspaceConfig,
};
