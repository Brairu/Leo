//! Avatar 2D vetorial do Leo v2 (fiel a `Partes avulsas/leo/body/avatar.py`).

pub mod bubble;
pub mod renderer;

pub use bubble::render_thought_bubble;
pub use renderer::{LeoAvatar, Pose, AVATAR_HEIGHT, AVATAR_WIDTH};
