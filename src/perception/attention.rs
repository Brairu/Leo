//! Atenção Visual 6D, detecção pura em CPU de blocos de texto,
//! ancoragem Set-of-Mark (SoM), curiosidade ativa e anomalias visuais.

use std::collections::VecDeque;

#[derive(Debug, Clone, Default)]
pub struct AttentionScore6D {
    pub novelty: f32,
    pub relevance: f32,
    pub curiosity: f32,
    pub saliency: f32,
    pub importance: f32,
    pub persistence: f32,
    pub total: f32,
}

#[derive(Debug, Clone)]
pub struct TextRegion {
    pub id: usize,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub density: f32,
    pub score: AttentionScore6D,
}

#[inline]
fn luma_at(rgba: &[u8], w: u32, x: u32, y: u32) -> i32 {
    let idx = ((y * w + x) * 4) as usize;
    if idx + 2 >= rgba.len() {
        return 0;
    }
    (rgba[idx] as i32 * 3 + rgba[idx + 1] as i32 * 6 + rgba[idx + 2] as i32) / 10
}

/// Detecta até 6 regiões densas em bordas horizontais (típicas de texto/código) em grade 8x8.
pub fn detect_text_regions(rgba: &[u8], w: u32, h: u32) -> Vec<TextRegion> {
    if w < 24 || h < 16 || rgba.len() < (w as usize * h as usize * 4) {
        return Vec::new();
    }

    const CELL: u32 = 8;
    let gw = (w / CELL) as usize;
    let gh = (h / CELL) as usize;
    if gw == 0 || gh == 0 {
        return Vec::new();
    }

    let mut active = vec![false; gw * gh];
    let mut cell_density = vec![0.0_f32; gw * gh];

    for cy in 0..gh {
        for cx in 0..gw {
            let x0 = (cx as u32) * CELL;
            let y0 = (cy as u32) * CELL;
            let mut edges = 0u32;
            let mut samples = 0u32;
            for py in y0..(y0 + CELL - 1) {
                for px in x0..(x0 + CELL - 1) {
                    let g = (luma_at(rgba, w, px + 1, py) - luma_at(rgba, w, px, py)).abs();
                    if g >= 24 {
                        edges += 1;
                    }
                    samples += 1;
                }
            }
            let rate = if samples > 0 {
                edges as f32 / samples as f32
            } else {
                0.0
            };
            let idx = cy * gw + cx;
            cell_density[idx] = rate;
            active[idx] = rate >= 0.14;
        }
    }

    let mut visited = vec![false; gw * gh];
    let mut boxes: Vec<TextRegion> = Vec::new();
    let mut queue = VecDeque::new();

    for sy in 0..gh {
        for sx in 0..gw {
            let start = sy * gw + sx;
            if !active[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.push_back((sx, sy));

            let (mut min_cx, mut max_cx) = (sx, sx);
            let (mut min_cy, mut max_cy) = (sy, sy);
            let mut sum_dens = 0.0_f32;
            let mut count = 0usize;

            while let Some((cx, cy)) = queue.pop_front() {
                min_cx = min_cx.min(cx);
                max_cx = max_cx.max(cx);
                min_cy = min_cy.min(cy);
                max_cy = max_cy.max(cy);
                sum_dens += cell_density[cy * gw + cx];
                count += 1;

                let neighbors = [
                    (cx.wrapping_sub(1), cy, cx > 0),
                    (cx + 1, cy, cx + 1 < gw),
                    (cx, cy.wrapping_sub(1), cy > 0),
                    (cx, cy + 1, cy + 1 < gh),
                ];
                for (nx, ny, ok) in neighbors {
                    if !ok {
                        continue;
                    }
                    let nidx = ny * gw + nx;
                    if active[nidx] && !visited[nidx] {
                        visited[nidx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }

            let rx = (min_cx as u32) * CELL;
            let ry = (min_cy as u32) * CELL;
            let rw = ((max_cx - min_cx + 1) as u32) * CELL;
            let rh = ((max_cy - min_cy + 1) as u32) * CELL;
            if rw >= 24 && rh >= 10 {
                let dens = (sum_dens / count.max(1) as f32).clamp(0.0, 1.0);
                boxes.push(TextRegion {
                    id: 0,
                    x: rx,
                    y: ry,
                    w: rw.min(w - rx),
                    h: rh.min(h - ry),
                    density: dens,
                    score: AttentionScore6D::default(),
                });
            }
        }
    }

    boxes.sort_by(|a, b| {
        let sa = (a.w * a.h) as f32 * a.density;
        let sb = (b.w * b.h) as f32 * b.density;
        sb.total_cmp(&sa)
    });
    boxes.truncate(6);
    for (idx, b) in boxes.iter_mut().enumerate() {
        b.id = idx + 1;
    }
    boxes
}

fn iou(a: &TextRegion, b: &TextRegion) -> f32 {
    let ax2 = a.x + a.w;
    let ay2 = a.y + a.h;
    let bx2 = b.x + b.w;
    let by2 = b.y + b.h;
    let ix1 = a.x.max(b.x);
    let iy1 = a.y.max(b.y);
    let ix2 = ax2.min(bx2);
    let iy2 = ay2.min(by2);
    if ix2 <= ix1 || iy2 <= iy1 {
        return 0.0;
    }
    let inter = ((ix2 - ix1) * (iy2 - iy1)) as f32;
    let union = (a.w * a.h + b.w * b.h) as f32 - inter;
    if union <= 0.0 {
        0.0
    } else {
        (inter / union).clamp(0.0, 1.0)
    }
}

/// Rastreador de atenção visual 6D com erro de predição para curiosidade ativa.
#[derive(Debug, Clone)]
pub struct VisualAttentionTracker {
    prev_regions: Vec<TextRegion>,
    predicted_change: f32,
}

impl Default for VisualAttentionTracker {
    fn default() -> Self {
        Self {
            prev_regions: Vec::new(),
            predicted_change: 0.15,
        }
    }
}

impl VisualAttentionTracker {
    /// Pontua as regiões em 6 dimensões `[0..1]` e retorna `(regiões_pontuadas, prediction_error)`.
    pub fn evaluate(
        &mut self,
        mut regions: Vec<TextRegion>,
        observed_change: f32,
        app_category: &str,
    ) -> (Vec<TextRegion>, f32) {
        let obs = observed_change.clamp(0.0, 1.0);
        let prediction_error = (obs - self.predicted_change).powi(2).clamp(0.0, 1.0);
        self.predicted_change = self.predicted_change * 0.75 + obs * 0.25;

        let relevance_base = match app_category {
            "coding" | "terminal" | "docs" => 0.85_f32,
            "browser" | "chat" => 0.65,
            "media" | "gaming" => 0.40,
            _ => 0.50,
        };

        for reg in &mut regions {
            let mut max_prev_pers = 0.0_f32;
            let mut matched = false;
            for prev in &self.prev_regions {
                if iou(reg, prev) > 0.15 {
                    matched = true;
                    max_prev_pers = max_prev_pers.max(prev.score.persistence);
                }
            }
            let persistence = if matched {
                (max_prev_pers + 0.25).clamp(0.0, 1.0)
            } else {
                0.15
            };
            let novelty = if matched { 0.25 } else { 0.85 };
            let saliency = (reg.density * 2.2).clamp(0.0, 1.0);
            let curiosity = (prediction_error * 2.5 + novelty * 0.4).clamp(0.0, 1.0);
            let area_norm = ((reg.w * reg.h) as f32 / (320.0 * 320.0)).clamp(0.05, 1.0);
            let importance = (relevance_base * 0.65 + area_norm * 0.35).clamp(0.0, 1.0);
            let total = (novelty * 0.16
                + relevance_base * 0.22
                + curiosity * 0.20
                + saliency * 0.16
                + importance * 0.14
                + persistence * 0.12)
                .clamp(0.0, 1.0);

            reg.score = AttentionScore6D {
                novelty,
                relevance: relevance_base,
                curiosity,
                saliency,
                importance,
                persistence,
                total,
            };
        }

        regions.sort_by(|a, b| b.score.total.total_cmp(&a.score.total));
        for (idx, reg) in regions.iter_mut().enumerate() {
            reg.id = idx + 1;
        }
        self.prev_regions = regions.clone();
        (regions, prediction_error)
    }
}

/// Detecta anomalias/erros visuais no texto OCR já sanitizado (sem vazar segredos).
pub fn detect_visual_anomaly(ocr_text: &str) -> Option<String> {
    let lower = ocr_text.to_lowercase();
    let patterns = [
        ("traceback", "Possível traceback Python na tela"),
        ("panic", "Possível panic em execução na tela"),
        ("segfault", "Falha de segmentação detectada"),
        ("fatal error", "Erro fatal detectado na tela"),
        ("http 500", "Erro HTTP 500 detectado"),
        ("exception", "Exceção detectada na tela"),
        ("error:", "Mensagem de erro detectada na tela"),
        ("failed", "Falha de build ou comando detectada"),
    ];
    for (pat, msg) in patterns {
        if lower.contains(pat) {
            return Some(msg.to_string());
        }
    }
    None
}
