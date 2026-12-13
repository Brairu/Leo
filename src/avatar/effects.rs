//! Efeitos procedurais do corpo do Leo:
//! - Mola 1D (Squash & Stretch)
//! - Ruído suave determinístico para respiração orgânica
//! - Cinemática inversa FABRIK 2-segmentos para antena sensorial
//! - Pool reciclável de partículas (corações, faíscas, notas musicais)
//! - Física pura da Bolinha Desktop (`BallPhysics`) + renderização vetorial

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, Paint, PathBuilder, Pixmap, Point, RadialGradient,
    SpreadMode, Stroke, Transform,
};

pub const BALL_SIZE: u32 = 44;

/// Mola amortecida 1D usada para Squash & Stretch ao pousar/cutucar/carinho.
#[derive(Debug, Clone)]
pub struct Spring1D {
    pub value: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Default for Spring1D {
    fn default() -> Self {
        Self {
            value: 0.0,
            velocity: 0.0,
            stiffness: 190.0,
            damping: 14.0,
        }
    }
}

impl Spring1D {
    pub fn impulse(&mut self, vel: f32) {
        self.velocity = (self.velocity + vel).clamp(-12.0, 12.0);
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.001, 0.05);
        let acc = -self.stiffness * self.value - self.damping * self.velocity;
        self.velocity += acc * dt;
        self.value = (self.value + self.velocity * dt).clamp(-0.22, 0.22);
    }
}

/// Ruído suave 1D determinístico (interpolação cúbica Hermite) em `[-1.0, 1.0]`.
pub fn smooth_noise_1d(t: f32) -> f32 {
    let i0 = t.floor() as i32;
    let frac = t - i0 as f32;
    let u = frac * frac * (3.0 - 2.0 * frac);

    let hash = |n: i32| -> f32 {
        let x = (n.wrapping_mul(374_761_393) ^ n.wrapping_mul(668_265_263)) as u32;
        let m = x.wrapping_mul(1_274_126_177);
        ((m & 0xFFFF) as f32 / 32768.0) - 1.0
    };

    let a = hash(i0);
    let b = hash(i0 + 1);
    a + (b - a) * u
}

/// Resolve cinemática inversa FABRIK de 2 segmentos em 2D (5 iterações).
/// Retorna `[origin, joint, end_effector]`.
pub fn solve_fabrik_2d(
    origin: (f32, f32),
    target: (f32, f32),
    seg1: f32,
    seg2: f32,
) -> [(f32, f32); 3] {
    let total = seg1 + seg2;
    let dx = target.0 - origin.0;
    let dy = target.1 - origin.1;
    let dist = dx.hypot(dy).max(1e-4);

    if dist >= total {
        let ux = dx / dist;
        let uy = dy / dist;
        let p1 = (origin.0 + ux * seg1, origin.1 + uy * seg1);
        let p2 = (p1.0 + ux * seg2, p1.1 + uy * seg2);
        return [origin, p1, p2];
    }

    let mut p1 = (origin.0, origin.1 - seg1);
    let mut p2;

    let move_toward = |from: (f32, f32), to: (f32, f32), len: f32| -> (f32, f32) {
        let vx = from.0 - to.0;
        let vy = from.1 - to.1;
        let d = vx.hypot(vy).max(1e-4);
        (to.0 + vx / d * len, to.1 + vy / d * len)
    };

    for _ in 0..5 {
        // Forward reaching
        p2 = target;
        p1 = move_toward(p1, p2, seg2);
        // Backward reaching
        let p0 = origin;
        p1 = move_toward(p1, p0, seg1);
        p2 = move_toward(p2, p1, seg2);
        let _ = p2;
    }

    p2 = move_toward(
        target,
        move_toward(p1, origin, seg1),
        seg2,
    );
    let _ = p2;
    let joint = move_toward(p1, origin, seg1);
    let end = move_toward(target, joint, seg2);
    [origin, joint, end]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    Heart,
    Spark,
    MusicNote,
}

#[derive(Debug, Clone, Copy)]
struct Particle {
    active: bool,
    kind: ParticleKind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            active: false,
            kind: ParticleKind::Spark,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            life: 0.0,
            max_life: 1.0,
        }
    }
}

/// Pool reciclável de até 24 partículas sem alocações por frame.
#[derive(Debug, Clone)]
pub struct ParticlePool {
    slots: [Particle; 24],
    cursor: usize,
}

impl Default for ParticlePool {
    fn default() -> Self {
        Self {
            slots: [Particle::default(); 24],
            cursor: 0,
        }
    }
}

impl ParticlePool {
    pub fn spawn(&mut self, kind: ParticleKind, x: f32, y: f32, vx: f32, vy: f32, max_life: f32) {
        let idx = self.cursor % self.slots.len();
        self.cursor = (self.cursor + 1) % self.slots.len();
        self.slots[idx] = Particle {
            active: true,
            kind,
            x,
            y,
            vx,
            vy,
            life: max_life,
            max_life: max_life.max(0.1),
        };
    }

    pub fn active_count(&self) -> usize {
        self.slots.iter().filter(|p| p.active).count()
    }

    pub fn step(&mut self, dt: f32) {
        for p in &mut self.slots {
            if !p.active {
                continue;
            }
            p.life -= dt;
            if p.life <= 0.0 {
                p.active = false;
                continue;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy -= 18.0 * dt;
        }
    }

    pub fn paint(&self, pixmap: &mut Pixmap, xform: Transform) {
        for p in &self.slots {
            if !p.active {
                continue;
            }
            let alpha = ((p.life / p.max_life).clamp(0.0, 1.0) * 230.0) as u8;
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            let color = match p.kind {
                ParticleKind::Heart => Color::from_rgba8(255, 92, 141, alpha),
                ParticleKind::Spark => Color::from_rgba8(64, 212, 255, alpha),
                ParticleKind::MusicNote => Color::from_rgba8(105, 240, 174, alpha),
            };
            paint.set_color(color);

            let mut pb = PathBuilder::new();
            match p.kind {
                ParticleKind::Heart => {
                    pb.push_circle(p.x - 2.0, p.y - 1.0, 2.2);
                    pb.push_circle(p.x + 2.0, p.y - 1.0, 2.2);
                    pb.move_to(p.x - 4.0, p.y);
                    pb.line_to(p.x, p.y + 4.5);
                    pb.line_to(p.x + 4.0, p.y);
                    pb.close();
                }
                ParticleKind::Spark => {
                    pb.move_to(p.x, p.y - 3.5);
                    pb.line_to(p.x + 2.5, p.y);
                    pb.line_to(p.x, p.y + 3.5);
                    pb.line_to(p.x - 2.5, p.y);
                    pb.close();
                }
                ParticleKind::MusicNote => {
                    pb.push_circle(p.x - 1.2, p.y + 2.0, 2.2);
                    pb.move_to(p.x + 0.8, p.y + 2.0);
                    pb.line_to(p.x + 0.8, p.y - 4.5);
                    pb.line_to(p.x + 4.0, p.y - 3.5);
                }
            }
            if let Some(path) = pb.finish() {
                if p.kind == ParticleKind::MusicNote {
                    let stroke = Stroke {
                        width: 1.6,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    };
                    pixmap.fill_path(&path, &paint, FillRule::Winding, xform, None);
                    pixmap.stroke_path(&path, &paint, &stroke, xform, None);
                } else {
                    pixmap.fill_path(&path, &paint, FillRule::Winding, xform, None);
                }
            }
        }
    }
}

/// Física pura da Bolinha Desktop (gravidade, quique e chute pelo Leo).
#[derive(Debug, Clone)]
pub struct BallPhysics {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
}

impl BallPhysics {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 140.0,
            vy: -120.0,
            size: BALL_SIZE as f32,
        }
    }

    pub fn step(&mut self, dt: f32, work_area: (i32, i32, i32, i32)) {
        let dt = dt.clamp(0.001, 0.05);
        let (al, at, ar, ab) = work_area;
        let min_x = al as f32;
        let max_x = (ar as f32 - self.size).max(min_x);
        let min_y = at as f32;
        let max_y = (ab as f32 - self.size).max(min_y);

        self.vy += 920.0 * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        if self.x <= min_x {
            self.x = min_x;
            self.vx = self.vx.abs() * 0.82;
        } else if self.x >= max_x {
            self.x = max_x;
            self.vx = -self.vx.abs() * 0.82;
        }

        if self.y <= min_y {
            self.y = min_y;
            self.vy = self.vy.abs() * 0.75;
        } else if self.y >= max_y {
            self.y = max_y;
            if self.vy.abs() > 75.0 {
                self.vy = -self.vy * 0.72;
            } else {
                self.vy = 0.0;
            }
            self.vx *= 0.985;
        }
    }

    /// Verifica colisão com o retângulo do Leo; se houver contato, chuta a bolinha para cima/lado.
    pub fn check_kick(&mut self, leo_x: f32, leo_y: f32, leo_w: f32, leo_h: f32) -> bool {
        let bcx = self.x + self.size * 0.5;
        let bcy = self.y + self.size * 0.5;
        let lcx = leo_x + leo_w * 0.5;
        let lcy = leo_y + leo_h * 0.65;

        let dx = bcx - lcx;
        let dy = bcy - lcy;
        if dx.abs() < (leo_w * 0.42) && dy.abs() < (leo_h * 0.40) {
            let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
            self.vx = dir * 290.0;
            self.vy = -420.0;
            self.x += dir * 16.0;
            return true;
        }
        false
    }
}

/// Renderiza a bolinha luminosa 44x44 com brilho especular em `Pixmap`.
pub fn render_ball_pixmap() -> Pixmap {
    let mut pixmap = Pixmap::new(BALL_SIZE, BALL_SIZE).expect("pixmap bolinha");
    let c = BALL_SIZE as f32 * 0.5;
    let r = c - 3.0;
    let mut pb = PathBuilder::new();
    pb.push_circle(c, c, r);
    if let Some(circle) = pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        if let Some(sh) = RadialGradient::new(
            Point::from_xy(c - 5.0, c - 6.0),
            Point::from_xy(c, c),
            r + 2.0,
            vec![
                GradientStop::new(0.0, Color::from_rgba8(255, 240, 210, 255)),
                GradientStop::new(0.35, Color::from_rgba8(255, 112, 67, 255)),
                GradientStop::new(1.0, Color::from_rgba8(183, 28, 28, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = sh;
        }
        pixmap.fill_path(&circle, &paint, FillRule::Winding, Transform::identity(), None);

        let mut border = Paint {
            anti_alias: true,
            ..Default::default()
        };
        border.set_color_rgba8(20, 20, 24, 220);
        pixmap.stroke_path(
            &circle,
            &border,
            &Stroke {
                width: 1.8,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
    pixmap
}
