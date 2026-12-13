//! Avatar 2D vetorial do Leo (fiel a `Partes avulsas/leo/body/avatar.py`).

pub mod bubble;
pub mod effects;
pub mod renderer;

pub use bubble::render_thought_bubble;
pub use effects::{
    render_ball_pixmap, smooth_noise_1d, solve_fabrik_2d, BallPhysics, ParticleKind, ParticlePool,
    Spring1D, BALL_SIZE,
};
pub use renderer::{LeoAvatar, Pose, AVATAR_FOOT_PADDING, AVATAR_HEIGHT, AVATAR_WIDTH};
