//! Renderizador 1:1 do avatar canônico de `Partes avulsas/leo/body/avatar.py` em `tiny-skia`.
//!
//! - Dimensão lógica: 160x180
//! - 10 poses oculares interpoladas exponencialmente
//! - Esteiras com 24 garras no perímetro real + 4 rodas com 3 raios giratórios
//! - Pescoço telescópico de 2 segmentos + cabeça binocular + pálpebras recortadas
//! - Decorações: sparkle (Feliz), tear (Triste), sweat (Assustado/Carregado), zzz (Dormindo)

use std::f32::consts::PI;

use crate::avatar::effects::{
    smooth_noise_1d, solve_fabrik_2d, ParticleKind, ParticlePool, Spring1D,
};
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

pub const AVATAR_WIDTH: u32 = 160;
pub const AVATAR_HEIGHT: u32 = 180;
/// Margem transparente inferior abaixo das garras da esteira (`180 - 162`).
pub const AVATAR_FOOT_PADDING: i32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Neutro,
    Feliz,
    Curioso,
    Bravo,
    Assustado,
    Triste,
    Dormindo,
    Travesso,
    Foco,
    Carregado,
}

impl Pose {
    pub const ALL: [Pose; 10] = [
        Pose::Neutro,
        Pose::Feliz,
        Pose::Curioso,
        Pose::Bravo,
        Pose::Assustado,
        Pose::Triste,
        Pose::Dormindo,
        Pose::Travesso,
        Pose::Foco,
        Pose::Carregado,
    ];

    pub fn from_emotion_str(s: &str) -> Self {
        match s {
            "Feliz" | "Empolgado" | "feliz" => Pose::Feliz,
            "Curioso" | "curioso" => Pose::Curioso,
            "Bravo" | "bravo" => Pose::Bravo,
            "Assustado" | "assustado" => Pose::Assustado,
            "Triste" | "triste" => Pose::Triste,
            "Dormindo" | "Exausto" | "dormindo" => Pose::Dormindo,
            "Travesso" | "travesso" => Pose::Travesso,
            "Foco" | "foco" => Pose::Foco,
            "Carregado" | "carregado" => Pose::Carregado,
            _ => Pose::Neutro,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Pose::Neutro => "Neutro",
            Pose::Feliz => "Feliz",
            Pose::Curioso => "Curioso",
            Pose::Bravo => "Bravo",
            Pose::Assustado => "Assustado",
            Pose::Triste => "Triste",
            Pose::Dormindo => "Dormindo",
            Pose::Travesso => "Travesso",
            Pose::Foco => "Foco",
            Pose::Carregado => "Carregado",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PoseParams {
    rgb: [f32; 3],
    top: f32,
    bot: f32,
    tilt: f32,
    scale: f32,
    pupil: f32,
    neck: f32,
    head_tilt: f32,
    look_down: f32,
    jitter: f32,
    asym: f32,
    smirk: f32,
}

fn pose_target(pose: Pose) -> PoseParams {
    match pose {
        Pose::Neutro => PoseParams {
            rgb: [0x4D as f32, 0xD0 as f32, 0xE1 as f32], // #4DD0E1
            top: 0.10, bot: 0.00, tilt: 0.00, scale: 1.00, pupil: 0.50,
            neck: 0.45, head_tilt: 0.0, look_down: 0.0, jitter: 0.0, asym: 0.00, smirk: 0.0,
        },
        Pose::Feliz => PoseParams {
            rgb: [0x69 as f32, 0xF0 as f32, 0xAE as f32], // #69F0AE
            top: 0.00, bot: 0.55, tilt: 0.00, scale: 1.06, pupil: 0.58,
            neck: 0.62, head_tilt: 0.0, look_down: 0.0, jitter: 0.0, asym: 0.00, smirk: 0.0,
        },
        Pose::Curioso => PoseParams {
            rgb: [0x40 as f32, 0xC4 as f32, 0xFF as f32], // #40C4FF
            top: 0.00, bot: 0.00, tilt: 0.00, scale: 1.04, pupil: 0.62,
            neck: 0.88, head_tilt: 11.0, look_down: 0.0, jitter: 0.0, asym: 0.22, smirk: 0.0,
        },
        Pose::Bravo => PoseParams {
            rgb: [0xFF as f32, 0x52 as f32, 0x52 as f32], // #FF5252
            top: 0.38, bot: 0.08, tilt: 0.95, scale: 0.96, pupil: 0.36,
            neck: 0.35, head_tilt: 0.0, look_down: 0.0, jitter: 0.5, asym: 0.00, smirk: 0.0,
        },
        Pose::Assustado => PoseParams {
            rgb: [0xFF as f32, 0xAB as f32, 0x40 as f32], // #FFAB40
            top: 0.00, bot: 0.00, tilt: -0.30, scale: 1.20, pupil: 0.22,
            neck: 0.08, head_tilt: 0.0, look_down: 0.0, jitter: 1.3, asym: 0.00, smirk: 0.0,
        },
        Pose::Triste => PoseParams {
            rgb: [0x79 as f32, 0x86 as f32, 0xCB as f32], // #7986CB
            top: 0.36, bot: 0.05, tilt: -0.95, scale: 0.96, pupil: 0.55,
            neck: 0.12, head_tilt: -8.0, look_down: 0.65, jitter: 0.0, asym: 0.00, smirk: 0.0,
        },
        Pose::Dormindo => PoseParams {
            rgb: [0x78 as f32, 0x90 as f32, 0x9C as f32], // #78909C
            top: 1.00, bot: 0.00, tilt: 0.00, scale: 1.00, pupil: 0.50,
            neck: 0.04, head_tilt: -7.0, look_down: 0.0, jitter: 0.0, asym: 0.00, smirk: 0.0,
        },
        Pose::Travesso => PoseParams {
            rgb: [0xFF as f32, 0x40 as f32, 0x81 as f32], // #FF4081
            top: 0.28, bot: 0.34, tilt: 0.38, scale: 1.00, pupil: 0.55,
            neck: 0.58, head_tilt: -8.0, look_down: 0.0, jitter: 0.0, asym: 0.00, smirk: 0.65,
        },
        Pose::Foco => PoseParams {
            rgb: [0xFF as f32, 0xD5 as f32, 0x4F as f32], // #FFD54F
            top: 0.30, bot: 0.16, tilt: 0.18, scale: 0.96, pupil: 0.46,
            neck: 0.52, head_tilt: 0.0, look_down: 0.0, jitter: 0.0, asym: 0.00, smirk: 0.0,
        },
        Pose::Carregado => PoseParams {
            rgb: [0xFF as f32, 0xCA as f32, 0x28 as f32], // #FFCA28
            top: 0.00, bot: 0.00, tilt: -0.20, scale: 1.16, pupil: 0.30,
            neck: 0.00, head_tilt: 0.0, look_down: 0.8, jitter: 0.4, asym: 0.00, smirk: 0.0,
        },
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba8(r, g, b, a)
}

fn outline_color() -> Color {
    rgba(0x12, 0x15, 0x1A, 255)
}

fn lid_color() -> Color {
    rgba(0x35, 0x3C, 0x46, 255)
}

fn scale_rgb(c: [f32; 3], factor: f32) -> Color {
    let f = |v: f32| -> u8 {
        if factor >= 1.0 {
            let t = (factor - 1.0).clamp(0.0, 1.0);
            (v + (255.0 - v) * t).round().clamp(0.0, 255.0) as u8
        } else {
            (v * factor).round().clamp(0.0, 255.0) as u8
        }
    };
    rgba(f(c[0]), f(c[1]), f(c[2]), 255)
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.01 {
        return Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
    }
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    let kx = rx * 0.552_284_8;
    let ky = ry * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - ry);
    pb.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
    pb.close();
    pb.finish()
}

pub(crate) fn load_system_font() -> Option<FontArc> {
    for path in &[
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(font);
            }
        }
    }
    None
}

pub struct LeoAvatar {
    pub w: f32,
    pub h: f32,
    rng: StdRng,
    pub t: f32,
    pub pose: Pose,
    cur: PoseParams,

    // Locomoção
    pub phase: f32,
    pub moving_f: f32,
    pub facing: f32,
    pub bob: f32,
    pub lean_x: f32,
    pub lean_deg: f32,
    pub spin_vel: f32,
    pub spin_angle: f32,

    // Olhar
    pub gaze: [f32; 2],
    idle_gaze: [f32; 2],
    next_saccade: f32,
    glance_target: Option<(f32, f32)>,
    glance_until: f32,
    glance_sweep: bool,
    last_cursor: Option<(f32, f32)>,
    last_cursor_move: f32,

    // Piscar
    blink_progress: f32,
    next_blink: f32,

    // Reações e decorações
    poke_timer: f32,
    deco_sparkle: f32,
    deco_tear: f32,
    deco_zzz: f32,
    deco_sweat: f32,
    pub energy: f32,
    pub music_playing: bool,
    pub squash: Spring1D,
    pub particles: ParticlePool,
    head_center: (f32, f32),
    font: Option<FontArc>,
}

type AvatarGeometry = (f32, f32, f32, f32, (f32, f32), (f32, f32), f32);

impl Default for LeoAvatar {
    fn default() -> Self {
        Self::new(AVATAR_WIDTH as f32, AVATAR_HEIGHT as f32, 42)
    }
}

impl LeoAvatar {
    pub fn new(width: f32, height: f32, seed: u64) -> Self {
        Self {
            w: width,
            h: height,
            rng: StdRng::seed_from_u64(seed),
            t: 0.0,
            pose: Pose::Neutro,
            cur: pose_target(Pose::Neutro),
            phase: 0.0,
            moving_f: 0.0,
            facing: 1.0,
            bob: 0.0,
            lean_x: 0.0,
            lean_deg: 0.0,
            spin_vel: 0.0,
            spin_angle: 0.0,
            gaze: [0.0, 0.0],
            idle_gaze: [0.0, 0.0],
            next_saccade: 1.0,
            glance_target: None,
            glance_until: 0.0,
            glance_sweep: false,
            last_cursor: None,
            last_cursor_move: -999.0,
            blink_progress: 1.0,
            next_blink: 2.5,
            poke_timer: 0.0,
            deco_sparkle: 0.0,
            deco_tear: 0.0,
            deco_zzz: 0.0,
            deco_sweat: 0.0,
            energy: 100.0,
            music_playing: false,
            squash: Spring1D::default(),
            particles: ParticlePool::default(),
            head_center: (width * 0.5, height * 0.5),
            font: load_system_font(),
        }
    }

    pub fn poke(&mut self) {
        self.poke_timer = 0.5;
        self.squash.impulse(-3.2);
        self.emit_sparks();
    }

    /// Reação física de Squash & Stretch ao aterrissar.
    pub fn on_land(&mut self, impact_vy: f32) {
        let strength = (impact_vy / 220.0).clamp(0.4, 3.8);
        self.squash.impulse(strength);
    }

    pub fn emit_hearts(&mut self) {
        let (hx, hy) = self.head_center;
        for (dx, vy) in [(-12.0, -34.0), (0.0, -44.0), (14.0, -30.0)] {
            self.particles
                .spawn(ParticleKind::Heart, hx + dx, hy - 18.0, dx * 0.6, vy, 1.1);
        }
    }

    pub fn emit_sparks(&mut self) {
        let (hx, hy) = self.head_center;
        for (dx, vy) in [(-16.0, -28.0), (16.0, -28.0)] {
            self.particles
                .spawn(ParticleKind::Spark, hx + dx, hy - 12.0, dx * 1.4, vy, 0.75);
        }
    }

    /// Aplica impulso de giro divertido (ex.: scroll do mouse sobre o avatar).
    pub fn spin(&mut self, impulse: f32) {
        self.spin_vel = (self.spin_vel + impulse).clamp(-360.0, 360.0);
    }

    pub fn glance_at(&mut self, gx: f32, gy: f32, seconds: f32, sweep: bool) {
        self.glance_target = Some((gx, gy));
        self.glance_until = self.t + seconds;
        self.glance_sweep = sweep;
    }

    pub fn head_local(&self) -> (f32, f32) {
        self.head_center
    }

    pub fn resolve_pose(emotion: &str, behavior: &str, dragging: bool) -> Pose {
        if dragging {
            return Pose::Carregado;
        }
        if behavior == "dormir" {
            return Pose::Dormindo;
        }
        if behavior == "trabalhar" {
            return Pose::Foco;
        }
        Pose::from_emotion_str(emotion)
    }

    /// Define imediatamente uma pose sem interpolação (útil para previews e testes).
    pub fn snap_to_pose(&mut self, pose: Pose) {
        self.pose = pose;
        self.cur = pose_target(pose);
        self.deco_sparkle = if pose == Pose::Feliz { 1.0 } else { 0.0 };
        self.deco_tear = if pose == Pose::Triste { 1.0 } else { 0.0 };
        self.deco_zzz = if pose == Pose::Dormindo { 1.0 } else { 0.0 };
        self.deco_sweat = if matches!(pose, Pose::Assustado | Pose::Carregado) {
            1.0
        } else {
            0.0
        };
        self.blink_progress = 1.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f32,
        emotion: &str,
        behavior: &str,
        moved_px: f32,
        cursor: Option<(f32, f32)>,
        widget_pos: (f32, f32),
        dragging: bool,
        energy: f32,
    ) {
        let dt = dt.clamp(0.001, 0.25);
        self.t += dt;
        self.energy = energy;
        self.pose = Self::resolve_pose(emotion, behavior, dragging);
        if self.glance_sweep
            && self.t < self.glance_until
            && matches!(
                self.pose,
                Pose::Neutro | Pose::Feliz | Pose::Curioso | Pose::Travesso
            )
        {
            self.pose = Pose::Foco;
        }

        let mut target = pose_target(self.pose);

        // Cansaço (energia < 35)
        let tired = ((35.0 - self.energy) / 35.0).clamp(0.0, 1.0);
        if !matches!(self.pose, Pose::Dormindo | Pose::Assustado | Pose::Carregado) {
            target.top = (target.top + tired * 0.42).clamp(0.0, 0.92);
            target.neck = (target.neck - tired * 0.25).clamp(0.0, 1.0);
        }

        // Susto por clique
        if self.poke_timer > 0.0 {
            self.poke_timer = (self.poke_timer - dt).max(0.0);
            target.scale += 0.16;
            target.pupil = (target.pupil - 0.2).max(0.18);
            target.top = 0.0;
            target.neck = (target.neck - 0.2).max(0.0);
        }

        // Interpolação exponencial a = 1 - exp(-dt * 9)
        let a = 1.0 - (-dt * 9.0).exp();
        self.cur.top += (target.top - self.cur.top) * a;
        self.cur.bot += (target.bot - self.cur.bot) * a;
        self.cur.tilt += (target.tilt - self.cur.tilt) * a;
        self.cur.scale += (target.scale - self.cur.scale) * a;
        self.cur.pupil += (target.pupil - self.cur.pupil) * a;
        self.cur.neck += (target.neck - self.cur.neck) * a;
        self.cur.head_tilt += (target.head_tilt - self.cur.head_tilt) * a;
        self.cur.look_down += (target.look_down - self.cur.look_down) * a;
        self.cur.jitter += (target.jitter - self.cur.jitter) * a;
        self.cur.asym += (target.asym - self.cur.asym) * a;
        self.cur.smirk += (target.smirk - self.cur.smirk) * a;
        for i in 0..3 {
            self.cur.rgb[i] += (target.rgb[i] - self.cur.rgb[i]) * a;
        }

        // Decorações
        let ad = 1.0 - (-dt * 5.0).exp();
        let want_sparkle = if self.pose == Pose::Feliz { 1.0 } else { 0.0 };
        let want_tear = if self.pose == Pose::Triste { 1.0 } else { 0.0 };
        let want_zzz = if self.pose == Pose::Dormindo { 1.0 } else { 0.0 };
        let want_sweat = if matches!(self.pose, Pose::Assustado | Pose::Carregado) {
            1.0
        } else {
            0.0
        };
        self.deco_sparkle += (want_sparkle - self.deco_sparkle) * ad;
        self.deco_tear += (want_tear - self.deco_tear) * ad;
        self.deco_zzz += (want_zzz - self.deco_zzz) * ad;
        self.deco_sweat += (want_sweat - self.deco_sweat) * ad;

        // Locomoção (esteira movida por moved_px real, nunca patina)
        self.phase += moved_px;
        let speed = moved_px.abs() / dt;
        let moving_target = if speed > 8.0 && !dragging { 1.0 } else { 0.0 };
        self.moving_f += (moving_target - self.moving_f) * (1.0 - (-dt * 8.0).exp());
        if moving_target > 0.0 && moved_px.abs() > 0.01 {
            self.facing = if moved_px > 0.0 { 1.0 } else { -1.0 };
        }
        self.bob = (self.phase * 0.38).sin() * 1.5 * self.moving_f;
        if self.music_playing && !dragging && self.pose != Pose::Dormindo {
            // Pulso rítmico sutil (~112 BPM, <= 4% de variação visual)
            let beat = (self.t * 11.7).sin();
            self.bob += beat * 1.3;
        }
        let al = 1.0 - (-dt * 6.0).exp();
        self.lean_x += (self.facing * 5.0 * self.moving_f - self.lean_x) * al;
        let music_tilt = if self.music_playing && !dragging && self.pose != Pose::Dormindo {
            (self.t * 5.85).sin() * 2.5
        } else {
            0.0
        };
        self.lean_deg += (self.facing * 4.0 * self.moving_f + music_tilt - self.lean_deg) * al;

        // Giro com scroll do mouse + retorno suave à posição neutra
        self.spin_angle += self.spin_vel * dt;
        self.spin_vel *= (-dt * 6.0).exp();
        self.spin_angle *= (-dt * 4.5).exp();
        self.spin_angle = self.spin_angle.clamp(-180.0, 180.0);

        self.update_blink(dt);
        self.update_gaze(dt, cursor, widget_pos, dragging);
        self.squash.step(dt);
        self.particles.step(dt);
        if self.music_playing && !dragging && self.pose != Pose::Dormindo && ((self.t * 2.5) as i32) != (((self.t - dt) * 2.5) as i32) {
            let (hx, hy) = self.head_center;
            self.particles
                .spawn(ParticleKind::MusicNote, hx + 18.0, hy - 20.0, 8.0, -26.0, 1.0);
        }
    }

    fn update_blink(&mut self, dt: f32) {
        if self.pose == Pose::Dormindo {
            self.blink_progress = 1.0;
            return;
        }
        if self.blink_progress >= 1.0 {
            if self.t >= self.next_blink {
                self.blink_progress = 0.0;
            }
        } else {
            self.blink_progress += dt / 0.16;
            if self.blink_progress >= 1.0 {
                let mut gap = if self.rng.gen::<f32>() < 0.18 {
                    0.22
                } else {
                    self.rng.gen_range(2.5..6.0)
                };
                if self.pose == Pose::Assustado {
                    gap += 3.0;
                }
                self.next_blink = self.t + gap;
            }
        }
    }

    fn update_gaze(
        &mut self,
        dt: f32,
        cursor: Option<(f32, f32)>,
        widget_pos: (f32, f32),
        dragging: bool,
    ) {
        let (hx, hy) = self.head_center;
        let head_gx = widget_pos.0 + hx;
        let head_gy = widget_pos.1 + hy;

        let (mut gx, mut gy) = if dragging {
            (0.0_f32, 0.8_f32)
        } else {
            let mut target: Option<(f32, f32)> = None;
            if self.t < self.glance_until {
                target = self.glance_target;
            } else if let Some(cpos) = cursor {
                if self.last_cursor.is_none_or(|prev| {
                    (cpos.0 - prev.0).abs() + (cpos.1 - prev.1).abs() > 3.0
                }) {
                    self.last_cursor_move = self.t;
                }
                self.last_cursor = Some(cpos);
                let near = (cpos.0 - head_gx).hypot(cpos.1 - head_gy) < 260.0;
                if near || (self.t - self.last_cursor_move) < 12.0 {
                    target = Some(cpos);
                }
            }

            if let Some((tx, ty)) = target {
                let dx = tx - head_gx;
                let dy = ty - head_gy;
                let dist = dx.hypot(dy);
                if dist < 1.0 {
                    (0.0, 0.0)
                } else {
                    let mag = (dist / 160.0).min(1.0);
                    (dx / dist * mag, dy / dist * mag)
                }
            } else {
                if self.t >= self.next_saccade {
                    self.idle_gaze = [
                        self.rng.gen_range(-0.55..0.55),
                        self.rng.gen_range(-0.3..0.3),
                    ];
                    self.next_saccade = self.t + self.rng.gen_range(1.2..3.5);
                }
                (
                    self.idle_gaze[0] + self.facing * 0.5 * self.moving_f,
                    self.idle_gaze[1],
                )
            }
        };

        if self.glance_sweep && self.t < self.glance_until && !dragging {
            gx += (self.t * 4.5).sin() * 0.5;
        }
        gy = (gy + self.cur.look_down).clamp(-1.0, 1.0);
        gx = gx.clamp(-1.0, 1.0);
        let k = 1.0 - (-dt * 16.0).exp();
        self.gaze[0] += (gx - self.gaze[0]) * k;
        self.gaze[1] += (gy - self.gaze[1]) * k;
    }

    fn geometry(&mut self) -> AvatarGeometry {
        let cx = self.w / 2.0;
        let ground = self.h - 20.0;
        let track_h = 26.0;
        let track_cy = ground - 2.0 - track_h / 2.0;
        let chassis_top = track_cy - track_h / 2.0 - 20.0 + self.bob + self.squash.value * 16.0;
        let breath = smooth_noise_1d(self.t * 0.9) * 1.2;
        let neck_len = 14.0 + 28.0 * self.cur.neck.clamp(0.0, 1.0) + breath;
        let base = (cx, chassis_top + 3.0);

        let (mut jx, mut jy) = (0.0_f32, 0.0_f32);
        if self.cur.jitter > 0.05 {
            jx = (self.t * 62.0).sin() * self.cur.jitter;
            jy = (self.t * 51.0).cos() * self.cur.jitter * 0.5;
        }
        let spin_tilt = (self.spin_angle * 0.15).clamp(-28.0, 28.0);
        let tilt = self.cur.head_tilt + self.lean_deg + spin_tilt;
        let attach = (cx + self.lean_x + jx, base.1 - neck_len + jy);
        let rad = tilt.to_radians();
        let hc_x = attach.0 + rad.sin() * 20.0;
        let hc_y = attach.1 - rad.cos() * 20.0;
        self.head_center = (hc_x, hc_y);
        (cx, ground, track_cy, chassis_top, base, attach, tilt)
    }

    /// Renderiza o robô inteiro em `pixmap` (limpa com transparência antes).
    pub fn paint(&mut self, pixmap: &mut Pixmap) {
        pixmap.fill(Color::TRANSPARENT);
        let scale = pixmap.width() as f32 / self.w;
        let xform = Transform::from_scale(scale, scale);

        let (cx, ground, track_cy, chassis_top, base, attach, tilt) = self.geometry();
        self.paint_shadow(pixmap, xform, cx, ground);
        self.paint_track(pixmap, xform, cx, track_cy);
        self.paint_chassis(pixmap, xform, cx, chassis_top);
        self.paint_neck(pixmap, xform, base, attach);
        self.paint_antenna(pixmap, xform, attach, tilt);
        self.paint_head(pixmap, xform, attach, tilt);
        self.particles.paint(pixmap, xform);
    }

    fn paint_antenna(&self, pixmap: &mut Pixmap, xform: Transform, attach: (f32, f32), tilt: f32) {
        let rad = tilt.to_radians();
        let origin = (
            attach.0 - rad.cos() * 18.0 + rad.sin() * 34.0,
            attach.1 - rad.sin() * 18.0 - rad.cos() * 34.0,
        );
        let target = (
            origin.0 + self.gaze[0] * 16.0,
            origin.1 - 16.0 + self.gaze[1] * 8.0,
        );
        let pts = solve_fabrik_2d(origin, target, 9.0, 8.0);
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        pb.line_to(pts[1].0, pts[1].1);
        pb.line_to(pts[2].0, pts[2].1);
        if let Some(path) = pb.finish() {
            let mut p = Paint {
                anti_alias: true,
                ..Default::default()
            };
            p.set_color_rgba8(0x64, 0x74, 0x8B, 255);
            pixmap.stroke_path(
                &path,
                &p,
                &Stroke {
                    width: 2.0,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                },
                xform,
                None,
            );
        }
        let mut tip_pb = PathBuilder::new();
        tip_pb.push_circle(pts[2].0, pts[2].1, 2.6);
        if let Some(tip) = tip_pb.finish() {
            let mut p = Paint {
                anti_alias: true,
                ..Default::default()
            };
            p.set_color(scale_rgb(self.cur.rgb, 1.1));
            pixmap.fill_path(&tip, &p, FillRule::Winding, xform, None);
        }
    }

    fn paint_shadow(&self, pixmap: &mut Pixmap, xform: Transform, cx: f32, ground: f32) {
        let Some(path) = ellipse_path(cx, ground, 60.0, 8.0) else {
            return;
        };
        let shader = RadialGradient::new(
            Point::from_xy(cx, ground),
            Point::from_xy(cx, ground),
            62.0,
            vec![
                GradientStop::new(0.0, rgba(0, 0, 0, 90)),
                GradientStop::new(1.0, rgba(0, 0, 0, 0)),
            ],
            SpreadMode::Pad,
            Transform::from_scale(1.0, 8.0 / 60.0).post_translate(0.0, ground * (1.0 - 8.0 / 60.0)),
        );
        let mut paint = Paint::default();
        if let Some(sh) = shader {
            paint.shader = sh;
        } else {
            paint.set_color_rgba8(0, 0, 0, 60);
        }
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, xform, None);
    }

    fn paint_track(&self, pixmap: &mut Pixmap, base_xform: Transform, cx: f32, cy: f32) {
        let l = 78.0_f32;
        let r = 13.0_f32;
        let perim = 2.0 * l + 2.0 * PI * r;
        let n = 24usize;
        let tf = base_xform.pre_translate(cx, cy);

        // Corpo da esteira com gradiente vertical
        if let Some(body_path) = rounded_rect_path(-52.0, -r, 104.0, 2.0 * r, r) {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            if let Some(sh) = LinearGradient::new(
                Point::from_xy(0.0, -r),
                Point::from_xy(0.0, r),
                vec![
                    GradientStop::new(0.0, rgba(0x34, 0x3A, 0x43, 255)),
                    GradientStop::new(1.0, rgba(0x1B, 0x1E, 0x24, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = sh;
            }
            pixmap.fill_path(&body_path, &paint, FillRule::Winding, tf, None);

            let mut stroke_paint = Paint::default();
            stroke_paint.set_color(outline_color());
            stroke_paint.anti_alias = true;
            let stroke = Stroke {
                width: 2.0,
                ..Stroke::default()
            };
            pixmap.stroke_path(&body_path, &stroke_paint, &stroke, tf, None);
        }

        // 24 garras no perímetro real
        let mut claw_paint = Paint::default();
        claw_paint.set_color(rgba(0x59, 0x62, 0x6F, 255));
        claw_paint.anti_alias = true;
        if let Some(claw_path) = rounded_rect_path(-2.4, -3.8, 4.8, 7.6, 1.2) {
            for i in 0..n {
                let s = (i as f32 * perim / n as f32 + self.phase).rem_euclid(perim);
                let (x, y, ang) = if s < l {
                    (-l / 2.0 + s, -r, 0.0)
                } else if s < l + PI * r {
                    let th = -PI / 2.0 + (s - l) / r;
                    (l / 2.0 + r * th.cos(), r * th.sin(), th.to_degrees() + 90.0)
                } else if s < 2.0 * l + PI * r {
                    (l / 2.0 - (s - l - PI * r), r, 180.0)
                } else {
                    let th = PI / 2.0 + (s - 2.0 * l - PI * r) / r;
                    (-l / 2.0 + r * th.cos(), r * th.sin(), th.to_degrees() + 90.0)
                };
                let claw_tf = tf.pre_translate(x, y).pre_rotate(ang);
                pixmap.fill_path(&claw_path, &claw_paint, FillRule::Winding, claw_tf, None);
            }
        }

        // Miolo escuro da esteira
        if let Some(core_path) = rounded_rect_path(-47.0, -9.0, 94.0, 18.0, 9.0) {
            let mut p = Paint::default();
            p.set_color(rgba(0x15, 0x18, 0x1D, 255));
            p.anti_alias = true;
            pixmap.fill_path(&core_path, &p, FillRule::Winding, tf, None);
        }

        // 4 rodas com 3 raios giratórios
        let wheels = [(-39.0_f32, 8.0_f32), (39.0, 8.0), (-13.0, 4.6), (13.0, 4.6)];
        for &(wx, wr) in &wheels {
            if let Some(w_path) = ellipse_path(wx, 0.0, wr, wr) {
                let mut fill_p = Paint::default();
                fill_p.set_color(rgba(0x4C, 0x55, 0x61, 255));
                fill_p.anti_alias = true;
                pixmap.fill_path(&w_path, &fill_p, FillRule::Winding, tf, None);

                let mut border_p = Paint::default();
                border_p.set_color(outline_color());
                border_p.anti_alias = true;
                pixmap.stroke_path(
                    &w_path,
                    &border_p,
                    &Stroke {
                        width: 1.4,
                        ..Stroke::default()
                    },
                    tf,
                    None,
                );
            }

            let mut spoke_p = Paint::default();
            spoke_p.set_color(rgba(0x2A, 0x2F, 0x37, 255));
            spoke_p.anti_alias = true;
            let ang0 = self.phase / wr;
            for k in 0..3 {
                let a = ang0 + k as f32 * (2.0 * PI / 3.0);
                let mut pb = PathBuilder::new();
                pb.move_to(wx, 0.0);
                pb.line_to(wx + a.cos() * wr * 0.8, a.sin() * wr * 0.8);
                if let Some(sp) = pb.finish() {
                    pixmap.stroke_path(
                        &sp,
                        &spoke_p,
                        &Stroke {
                            width: 1.4,
                            ..Stroke::default()
                        },
                        tf,
                        None,
                    );
                }
            }
        }
    }

    fn paint_chassis(&self, pixmap: &mut Pixmap, xform: Transform, cx: f32, top: f32) {
        if let Some(rect_path) = rounded_rect_path(cx - 32.0, top, 64.0, 24.0, 9.0) {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            if let Some(sh) = LinearGradient::new(
                Point::from_xy(0.0, top),
                Point::from_xy(0.0, top + 24.0),
                vec![
                    GradientStop::new(0.0, rgba(0x56, 0x61, 0x70, 255)),
                    GradientStop::new(1.0, rgba(0x2B, 0x30, 0x38, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = sh;
            }
            pixmap.fill_path(&rect_path, &paint, FillRule::Winding, xform, None);

            let mut sp = Paint::default();
            sp.set_color(outline_color());
            sp.anti_alias = true;
            pixmap.stroke_path(
                &rect_path,
                &sp,
                &Stroke {
                    width: 2.0,
                    ..Stroke::default()
                },
                xform,
                None,
            );
        }

        // Painel frontal
        if let Some(panel) = rounded_rect_path(cx - 6.0, top + 6.0, 32.0, 12.0, 4.0) {
            let mut p = Paint::default();
            p.set_color(rgba(0x20, 0x24, 0x2A, 255));
            p.anti_alias = true;
            pixmap.fill_path(&panel, &p, FillRule::Winding, xform, None);
        }

        // LED de energia
        let led_col = if self.energy > 50.0 {
            rgba(0x69, 0xF0, 0xAE, 255)
        } else if self.energy > 25.0 {
            rgba(0xFF, 0xD7, 0x40, 255)
        } else if self.energy < 15.0 && ((self.t * 3.0) as i32) % 2 == 0 {
            rgba(0x5A, 0x1F, 0x1F, 255)
        } else {
            rgba(0xFF, 0x52, 0x52, 255)
        };
        if let Some(led) = ellipse_path(cx - 19.0, top + 12.0, 3.6, 3.6) {
            let mut p = Paint::default();
            p.set_color(led_col);
            p.anti_alias = true;
            pixmap.fill_path(&led, &p, FillRule::Winding, xform, None);

            let mut sp = Paint::default();
            sp.set_color(outline_color());
            sp.anti_alias = true;
            pixmap.stroke_path(
                &led,
                &sp,
                &Stroke {
                    width: 1.2,
                    ..Stroke::default()
                },
                xform,
                None,
            );
        }
    }

    fn paint_neck(
        &self,
        pixmap: &mut Pixmap,
        xform: Transform,
        base: (f32, f32),
        attach: (f32, f32),
    ) {
        let mid = ((base.0 + attach.0) * 0.5, (base.1 + attach.1) * 0.5);

        let mut draw_seg = |p0: (f32, f32), p1: (f32, f32), width: f32, col: Color| {
            let mut pb = PathBuilder::new();
            pb.move_to(p0.0, p0.1);
            pb.line_to(p1.0, p1.1);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(col);
                paint.anti_alias = true;
                let stroke = Stroke {
                    width,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                };
                pixmap.stroke_path(&path, &paint, &stroke, xform, None);
            }
        };

        draw_seg(base, mid, 11.0, outline_color());
        draw_seg(base, mid, 8.0, rgba(0x47, 0x50, 0x5C, 255));
        draw_seg(mid, attach, 8.0, outline_color());
        draw_seg(mid, attach, 5.0, rgba(0x69, 0x74, 0x7F, 255));

        for &(jx, jy, rx, ry) in &[(mid.0, mid.1, 5.0, 3.2), (base.0, base.1, 7.0, 4.0)] {
            if let Some(joint) = ellipse_path(jx, jy, rx, ry) {
                let mut fp = Paint::default();
                fp.set_color(rgba(0x59, 0x62, 0x6F, 255));
                fp.anti_alias = true;
                pixmap.fill_path(&joint, &fp, FillRule::Winding, xform, None);

                let mut sp = Paint::default();
                sp.set_color(outline_color());
                sp.anti_alias = true;
                pixmap.stroke_path(
                    &joint,
                    &sp,
                    &Stroke {
                        width: 1.4,
                        ..Stroke::default()
                    },
                    xform,
                    None,
                );
            }
        }
    }

    fn paint_head(
        &self,
        pixmap: &mut Pixmap,
        base_xform: Transform,
        attach: (f32, f32),
        tilt: f32,
    ) {
        let tf = base_xform
            .pre_translate(attach.0, attach.1)
            .pre_rotate(tilt);

        // Cabeça arredondada
        if let Some(head_path) = rounded_rect_path(-42.0, -40.0, 84.0, 40.0, 18.0) {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            if let Some(sh) = LinearGradient::new(
                Point::from_xy(0.0, -40.0),
                Point::from_xy(0.0, 0.0),
                vec![
                    GradientStop::new(0.0, rgba(0x58, 0x63, 0x6F, 255)),
                    GradientStop::new(1.0, rgba(0x2B, 0x30, 0x38, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = sh;
            }
            pixmap.fill_path(&head_path, &paint, FillRule::Winding, tf, None);

            let mut sp = Paint::default();
            sp.set_color(outline_color());
            sp.anti_alias = true;
            pixmap.stroke_path(
                &head_path,
                &sp,
                &Stroke {
                    width: 2.0,
                    ..Stroke::default()
                },
                tf,
                None,
            );
        }

        // Brilho superior
        if let Some(shine) = rounded_rect_path(-30.0, -37.0, 60.0, 6.0, 3.0) {
            let mut p = Paint::default();
            p.set_color(rgba(255, 255, 255, 34));
            p.anti_alias = true;
            pixmap.fill_path(&shine, &p, FillRule::Winding, tf, None);
        }

        let blink = if self.blink_progress < 1.0 {
            (PI * self.blink_progress).sin()
        } else {
            0.0
        };
        let gx = self.gaze[0];
        let gy = self.gaze[1];

        for &side in &[-1.0_f32, 1.0_f32] {
            let scale = self.cur.scale
                + if side > 0.0 {
                    self.cur.asym
                } else {
                    -self.cur.asym * 0.3
                };
            let r = 14.5 * scale;
            let mut top = self.cur.top;
            if self.cur.smirk > 0.01 {
                top += self.cur.smirk * if side < 0.0 { 0.25 } else { -0.15 };
            }
            top = top.max(blink).clamp(0.0, 1.0);
            self.paint_eye(
                pixmap,
                tf,
                side * 21.0,
                -20.0,
                r,
                side,
                gx,
                gy,
                top,
                self.cur.bot.clamp(0.0, 1.0),
                self.cur.tilt,
                self.cur.pupil,
            );
        }

        self.paint_decorations(pixmap, tf);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_eye(
        &self,
        pixmap: &mut Pixmap,
        tf: Transform,
        cx: f32,
        cy: f32,
        r: f32,
        side: f32,
        gx: f32,
        gy: f32,
        top: f32,
        bot: f32,
        tilt: f32,
        pupil: f32,
    ) {
        let closed = top > 0.97;
        let rgb = self.cur.rgb;
        let glow_mid = scale_rgb(rgb, 1.0);

        // Halo radial externo
        if !closed {
            if let Some(halo_path) = ellipse_path(cx, cy, r + 10.0, r + 10.0) {
                let alpha = (85.0 * (1.0 - top)).round().clamp(0.0, 255.0) as u8;
                let mut col_mid = glow_mid;
                col_mid.set_alpha(alpha as f32 / 255.0);
                let mut col_edge = glow_mid;
                col_edge.set_alpha(0.0);

                let mut paint = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                if let Some(sh) = RadialGradient::new(
                    Point::from_xy(cx, cy),
                    Point::from_xy(cx, cy),
                    r + 10.0,
                    vec![
                        GradientStop::new(0.55, col_mid),
                        GradientStop::new(1.0, col_edge),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = sh;
                    pixmap.fill_path(&halo_path, &paint, FillRule::Winding, tf, None);
                }
            }
        }

        // Encaixe escuro
        if let Some(socket) = ellipse_path(cx, cy, r + 2.5, r + 2.5) {
            let mut fp = Paint::default();
            fp.set_color(rgba(0x0E, 0x10, 0x13, 255));
            fp.anti_alias = true;
            pixmap.fill_path(&socket, &fp, FillRule::Winding, tf, None);

            let mut sp = Paint::default();
            sp.set_color(outline_color());
            sp.anti_alias = true;
            pixmap.stroke_path(
                &socket,
                &sp,
                &Stroke {
                    width: 1.6,
                    ..Stroke::default()
                },
                tf,
                None,
            );
        }

        // Lente com gradiente radial
        let Some(lens_path) = ellipse_path(cx, cy, r, r) else {
            return;
        };
        {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            let light = scale_rgb(rgb, 1.5);
            let dark = scale_rgb(rgb, 1.0 / 2.8);
            if let Some(sh) = RadialGradient::new(
                Point::from_xy(cx + gx * r * 0.3, cy + gy * r * 0.3),
                Point::from_xy(cx + gx * r * 0.3, cy + gy * r * 0.3),
                r * 1.05,
                vec![
                    GradientStop::new(0.0, light),
                    GradientStop::new(0.55, glow_mid),
                    GradientStop::new(1.0, dark),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = sh;
            }
            pixmap.fill_path(&lens_path, &paint, FillRule::Winding, tf, None);
        }

        // Pupila + 2 brilhos brancos
        let px = cx + gx * r * 0.42;
        let py = cy + gy * r * 0.42;
        let pr = r * pupil;
        if let Some(pup) = ellipse_path(px, py, pr, pr) {
            let mut p = Paint::default();
            p.set_color(rgba(0x0A, 0x0C, 0x0F, 255));
            p.anti_alias = true;
            pixmap.fill_path(&pup, &p, FillRule::Winding, tf, None);
        }
        let hl1 = (r * 0.16).max(1.3);
        if let Some(h1) = ellipse_path(px - pr * 0.45, py - pr * 0.5, hl1, hl1) {
            let mut p = Paint::default();
            p.set_color(rgba(255, 255, 255, 235));
            p.anti_alias = true;
            pixmap.fill_path(&h1, &p, FillRule::Winding, tf, None);
        }
        let hl2 = (r * 0.07).max(0.9);
        if let Some(h2) = ellipse_path(px + pr * 0.5, py + pr * 0.45, hl2, hl2) {
            let mut p = Paint::default();
            p.set_color(rgba(255, 255, 255, 140));
            p.anti_alias = true;
            pixmap.fill_path(&h2, &p, FillRule::Winding, tf, None);
        }

        // Pálpebras recortadas exatamente no círculo da lente via Mask
        if top > 0.001 || tilt.abs() > 0.001 || bot > 0.01 {
            if let Some(mut mask) = Mask::new(pixmap.width(), pixmap.height()) {
                mask.fill_path(&lens_path, FillRule::Winding, true, tf);

                let mut lid_paint = Paint::default();
                lid_paint.set_color(lid_color());
                lid_paint.anti_alias = true;

                let slope = -side * tilt;
                let edge_y = cy - r + 2.0 * r * top;
                let x0 = cx - 2.2 * r;
                let x1 = cx + 2.2 * r;
                let y0 = edge_y + slope * (x0 - cx);
                let y1 = edge_y + slope * (x1 - cx);

                if top > 0.001 || tilt.abs() > 0.001 {
                    let mut pb = PathBuilder::new();
                    pb.move_to(x0, y0);
                    pb.line_to(x1, y1);
                    pb.line_to(x1, cy - 3.0 * r);
                    pb.line_to(x0, cy - 3.0 * r);
                    pb.close();
                    if let Some(poly) = pb.finish() {
                        pixmap.fill_path(&poly, &lid_paint, FillRule::Winding, tf, Some(&mask));
                    }

                    if top > 0.02 || tilt.abs() > 0.02 {
                        let mut pb_line = PathBuilder::new();
                        pb_line.move_to(x0, y0);
                        pb_line.line_to(x1, y1);
                        if let Some(line) = pb_line.finish() {
                            let mut lp = Paint::default();
                            lp.set_color(outline_color());
                            lp.anti_alias = true;
                            pixmap.stroke_path(
                                &line,
                                &lp,
                                &Stroke {
                                    width: 1.4,
                                    ..Stroke::default()
                                },
                                tf,
                                Some(&mask),
                            );
                        }
                    }
                }

                if bot > 0.01 {
                    let ellipse_cy = cy + r * (1.9 - 1.3 * bot);
                    if let Some(bot_lid) = ellipse_path(cx, ellipse_cy, 1.5 * r, 0.9 * r) {
                        pixmap.fill_path(&bot_lid, &lid_paint, FillRule::Winding, tf, Some(&mask));
                    }
                }
            }
        }

        // Olho fechado: arco de cílios
        if closed {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.7, cy + 1.0);
            pb.quad_to(cx, cy + r * 0.45, cx + r * 0.7, cy + 1.0);
            if let Some(arc) = pb.finish() {
                let mut p = Paint::default();
                p.set_color(outline_color());
                p.anti_alias = true;
                pixmap.stroke_path(
                    &arc,
                    &p,
                    &Stroke {
                        width: 1.8,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    tf,
                    None,
                );
            }
        }
    }

    fn paint_decorations(&self, pixmap: &mut Pixmap, tf: Transform) {
        let t = self.t;
        let rgb = self.cur.rgb;

        // Sparkles (Feliz)
        if self.deco_sparkle > 0.03 {
            let col_base = scale_rgb(rgb, 1.35);
            let alpha = (240.0 * self.deco_sparkle).round().clamp(0.0, 255.0) as u8;
            let edge_a = (150.0 * self.deco_sparkle).round().clamp(0.0, 255.0) as u8;
            let mut col = col_base;
            col.set_alpha(alpha as f32 / 255.0);

            for &(x, y, ph) in &[(-37.0_f32, -46.0_f32, 0.0_f32), (39.0, -44.0, 2.1)] {
                let s = (3.0 + 2.4 * (0.5 + 0.5 * (t * 6.0 + ph).sin())) * self.deco_sparkle;
                let mut pb = PathBuilder::new();
                pb.move_to(x, y - s * 1.7);
                pb.line_to(x + s * 0.45, y - s * 0.45);
                pb.line_to(x + s * 1.7, y);
                pb.line_to(x + s * 0.45, y + s * 0.45);
                pb.line_to(x, y + s * 1.7);
                pb.line_to(x - s * 0.45, y + s * 0.45);
                pb.line_to(x - s * 1.7, y);
                pb.line_to(x - s * 0.45, y - s * 0.45);
                pb.close();
                if let Some(star) = pb.finish() {
                    let mut fp = Paint::default();
                    fp.set_color(col);
                    fp.anti_alias = true;
                    pixmap.fill_path(&star, &fp, FillRule::Winding, tf, None);

                    let mut sp = Paint::default();
                    sp.set_color(rgba(18, 21, 26, edge_a));
                    sp.anti_alias = true;
                    pixmap.stroke_path(
                        &star,
                        &sp,
                        &Stroke {
                            width: 0.9,
                            ..Stroke::default()
                        },
                        tf,
                        None,
                    );
                }
            }
        }

        // Lágrima (Triste)
        if self.deco_tear > 0.03 {
            let prog = (t * 0.55) % 1.0;
            let y = -20.0 + 13.0 + prog * 24.0;
            let alpha = (220.0 * self.deco_tear * (1.0 - prog * 0.8))
                .round()
                .clamp(0.0, 255.0) as u8;
            let edge_a = (120.0 * self.deco_tear).round().clamp(0.0, 255.0) as u8;
            let mut fp = Paint::default();
            fp.set_color(rgba(0x81, 0xD4, 0xFA, alpha));
            fp.anti_alias = true;

            let mut sp = Paint::default();
            sp.set_color(rgba(18, 21, 26, edge_a));
            sp.anti_alias = true;

            if let Some(drop) = ellipse_path(-27.0, y, 3.0, 3.6) {
                pixmap.fill_path(&drop, &fp, FillRule::Winding, tf, None);
                pixmap.stroke_path(
                    &drop,
                    &sp,
                    &Stroke {
                        width: 0.9,
                        ..Stroke::default()
                    },
                    tf,
                    None,
                );
            }
            let mut pb = PathBuilder::new();
            pb.move_to(-27.0, y - 7.0);
            pb.line_to(-30.0, y - 1.8);
            pb.line_to(-24.0, y - 1.8);
            pb.close();
            if let Some(tip) = pb.finish() {
                pixmap.fill_path(&tip, &fp, FillRule::Winding, tf, None);
            }
        }

        // Gota de suor (Assustado / Carregado)
        if self.deco_sweat > 0.03 {
            let bob = (t * 7.0).sin() * 1.2;
            let alpha = (230.0 * self.deco_sweat).round().clamp(0.0, 255.0) as u8;
            let x = 40.0;
            let y = -34.0 + bob;
            let mut fp = Paint::default();
            fp.set_color(rgba(0xB3, 0xE5, 0xFC, alpha));
            fp.anti_alias = true;
            if let Some(drop) = ellipse_path(x, y, 3.0, 3.6) {
                pixmap.fill_path(&drop, &fp, FillRule::Winding, tf, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(x, y - 7.5);
            pb.line_to(x - 2.8, y - 1.5);
            pb.line_to(x + 2.8, y - 1.5);
            pb.close();
            if let Some(tip) = pb.finish() {
                pixmap.fill_path(&tip, &fp, FillRule::Winding, tf, None);
            }
        }

        // Zzz (Dormindo)
        if self.deco_zzz > 0.03 {
            if let Some(font) = &self.font {
                for i in 0..3 {
                    let prog = ((t * 0.45) + i as f32 / 3.0) % 1.0;
                    let alpha = (230.0 * self.deco_zzz * (PI * prog).sin())
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    if alpha < 4 {
                        continue;
                    }
                    let size = (9.0 + i as f32 * 2.5) * 1.3;
                    let gx = 38.0 + prog * 12.0 + i as f32 * 3.0;
                    let gy = -30.0 - prog * 26.0;
                    draw_glyph_char(pixmap, font, 'z', size, gx, gy, [0xCF, 0xD8, 0xDC, alpha], tf);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_glyph_char(
    pixmap: &mut Pixmap,
    font: &FontArc,
    ch: char,
    px_size: f32,
    x: f32,
    y: f32,
    rgba8: [u8; 4],
    tf: Transform,
) {
    let scaled = font.as_scaled(PxScale::from(px_size));
    let mut glyph = scaled.scaled_glyph(ch);
    let mut pt = Point::from_xy(x, y);
    tf.map_point(&mut pt);
    glyph.position = ab_glyph::point(pt.x, pt.y);

    if let Some(outlined) = font.outline_glyph(glyph) {
        let bounds = outlined.px_bounds();
        let w = pixmap.width() as i32;
        let h = pixmap.height() as i32;
        let data = pixmap.data_mut();
        outlined.draw(|gx, gy, cov| {
            let px = bounds.min.x as i32 + gx as i32;
            let py = bounds.min.y as i32 + gy as i32;
            if px < 0 || py < 0 || px >= w || py >= h {
                return;
            }
            let a = (cov * rgba8[3] as f32 / 255.0).clamp(0.0, 1.0);
            if a <= 0.001 {
                return;
            }
            let idx = ((py as usize) * (w as usize) + (px as usize)) * 4;
            let sr = rgba8[0] as f32 * a;
            let sg = rgba8[1] as f32 * a;
            let sb = rgba8[2] as f32 * a;
            let inv = 1.0 - a;
            data[idx] = (sr + data[idx] as f32 * inv).round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = (sg + data[idx + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = (sb + data[idx + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
            data[idx + 3] = (a * 255.0 + data[idx + 3] as f32 * inv).round().clamp(0.0, 255.0) as u8;
        });
    }
}
