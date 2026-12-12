//! Renderizador do balão de pensamento flutuante em `tiny-skia` + `ab_glyph`.

use ab_glyph::{Font, PxScale, ScaleFont};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::avatar::renderer::{draw_glyph_char, load_system_font};

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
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

pub fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let clipped: String = trimmed.chars().take(150).collect();
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in clipped.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Renderiza o balão de pensamento escuro com borda `#38BDF8` e pontinha inferior.
pub fn render_thought_bubble(text: &str) -> Pixmap {
    let lines = wrap_text(text, 32);
    let line_count = lines.len().max(1);
    let width = 260u32;
    let body_h = (22 + line_count * 17) as f32;
    let total_h = (body_h + 14.0) as u32;

    let mut pixmap = Pixmap::new(width, total_h).expect("pixmap balão válido");
    pixmap.fill(Color::TRANSPARENT);

    // Corpo do balão
    if let Some(rect) = rounded_rect(4.0, 4.0, width as f32 - 8.0, body_h, 10.0) {
        let mut fp = Paint::default();
        fp.set_color_rgba8(23, 27, 34, 240); // #171B22
        fp.anti_alias = true;
        pixmap.fill_path(&rect, &fp, FillRule::Winding, Transform::identity(), None);

        let mut sp = Paint::default();
        sp.set_color_rgba8(0x38, 0xBD, 0xF8, 220); // #38BDF8
        sp.anti_alias = true;
        pixmap.stroke_path(
            &rect,
            &sp,
            &Stroke {
                width: 1.5,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }

    // Pontinha inferior
    let cx = width as f32 * 0.5;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - 8.0, body_h + 3.5);
    pb.line_to(cx + 8.0, body_h + 3.5);
    pb.line_to(cx, body_h + 12.0);
    pb.close();
    if let Some(tail) = pb.finish() {
        let mut fp = Paint::default();
        fp.set_color_rgba8(23, 27, 34, 240);
        fp.anti_alias = true;
        pixmap.fill_path(&tail, &fp, FillRule::Winding, Transform::identity(), None);
    }

    // Texto
    if let Some(font) = load_system_font() {
        let px_size = 13.5_f32;
        let scaled = font.as_scaled(PxScale::from(px_size));
        for (idx, line) in lines.iter().enumerate() {
            let mut cursor_x = 14.0_f32;
            let baseline_y = 22.0 + idx as f32 * 17.0;
            let mut prev_id = None;
            for ch in line.chars() {
                let gid = font.glyph_id(ch);
                if let Some(prev) = prev_id {
                    cursor_x += scaled.kern(prev, gid);
                }
                draw_glyph_char(
                    &mut pixmap,
                    &font,
                    ch,
                    px_size,
                    cursor_x,
                    baseline_y,
                    [0xF1, 0xF5, 0xF9, 255],
                    Transform::identity(),
                );
                cursor_x += scaled.h_advance(gid);
                prev_id = Some(gid);
            }
        }
    }

    pixmap
}
