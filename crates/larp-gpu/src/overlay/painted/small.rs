//! The small performance panel: one line in the style of the others, the frame rate (and with frame
//! generation the rate shown), the average rate when it is on, then unless hidden the frame time
//! and the 1 % low.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas};
use super::paint::Snapshot;

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// The small panel: one line in the medium panel's style, the frame rate (and with frame
/// generation the rate shown), then unless hidden the frame time and the 1 % low.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    let t = panels::theme();
    let mut parts: Vec<(String, i32, [u8; 3])> = vec![
        (format!("{:.0}", s.fps), 600, t.heading),
        ("FPS".into(), 400, t.dim),
    ];
    if s.generation.0 > 1 {
        parts.push(("FG".into(), 400, t.dim));
        if !s.generation.1.is_empty() {
            parts.push((s.generation.1.into(), 401, t.accent));
        }
        parts.push((format!("{:.0}", s.screen_fps), 600, t.ok));
    }
    if panels::shows(Part::Average) && s.counted && s.avg_fps > 0.0 {
        parts.push((format!("{:.0}", s.avg_fps), 600, t.heading));
        parts.push(("AVG".into(), 400, t.dim));
    }
    if panels::shows(Part::SmallDetail) {
        parts.push((format!("{:.1}", s.frame_ms), 600, t.heading));
        parts.push(("ms".into(), 400, t.dim));
        if s.counted {
            let low_color = if s.low1_fps < s.fps * 0.55 { t.warn } else { t.heading };
            parts.push(("1%".into(), 400, t.dim));
            parts.push((format!("{:.0}", s.low1_fps), 600, low_color));
        }
    }
    let size = 18.0;
    let pad = 14.0;
    let gaps: Vec<f32> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                0.0
            } else if p.1 == 401 {
                4.0
            } else if p.1 == 600
                && parts[i - 1].1 == 400
                && parts[i - 1].0 != "FG"
                && parts[i - 1].0 != "1%"
            {
                14.0
            } else {
                6.0
            }
        })
        .collect();
    // Drawn on a wide picture first, then cut to what it took: the same room at both ends.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((1400.0 * k).ceil() as u32, h);
    c.k = k;
    let mut x = pad;
    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        x += gaps[i];
        if *weight == 401 {
            // Tiny tightly-fitted bordered tag box showing active FG (DL, Xe, FS, MV, DT).
            let tag_size = 9.5;
            let pad_x = 2.0;
            let mid = 17.0;
            let scan_x = ((x + pad_x) * k).floor().max(0.0) as u32;
            let tw = c.text(
                (x + pad_x) * k,
                (mid - tag_size * 0.62) * k,
                tag_size * k,
                400,
                *colour,
                1.0,
                Align::Left,
                t,
            ) / k;
            let mut min_x = c.w;
            let mut max_x = 0u32;
            let mut min_y = h;
            let mut max_y = 0u32;
            for py in 0..h {
                for px in scan_x..c.w {
                    if c.px[((py * c.w + px) * 4 + 3) as usize] > 0 {
                        min_x = min_x.min(px);
                        max_x = max_x.max(px);
                        min_y = min_y.min(py);
                        max_y = max_y.max(py);
                    }
                }
            }
            if min_x <= max_x && min_y <= max_y {
                let pad_px = (1.5 * k).round().max(1.0) as u32;
                let x0 = min_x.saturating_sub(pad_px).max(1);
                let x1 = (max_x + pad_px).min(c.w - 1);
                let y0 = min_y.saturating_sub(pad_px);
                let y1 = (max_y + pad_px).min(h - 1);
                let [br, bg, bb] = *colour;
                let a = 0.65f32;
                for py in y0..=y1 {
                    for px in x0..=x1 {
                        if px == x0 || px == x1 || py == y0 || py == y1 {
                            let idx = ((py * c.w + px) * 4) as usize;
                            c.px[idx] = ((br as f32 * a) + c.px[idx] as f32 * (1.0 - a)).min(255.0) as u8;
                            c.px[idx + 1] = ((bg as f32 * a) + c.px[idx + 1] as f32 * (1.0 - a)).min(255.0) as u8;
                            c.px[idx + 2] = ((bb as f32 * a) + c.px[idx + 2] as f32 * (1.0 - a)).min(255.0) as u8;
                            c.px[idx + 3] = ((255.0 * a) + c.px[idx + 3] as f32 * (1.0 - a)).min(255.0) as u8;
                        }
                    }
                }
                x = (x1 as f32 / k) + 1.0;
            } else {
                x += tw + pad_x * 2.0;
            }
            continue;
        }
        // (Each text's middle on the box's: the figures are drawn larger than the size asked,
        // `canvas::FIGURES`, and Bahnschrift sits a little lower in its cell.)
        let (drawn, lift) = if *weight >= 600 {
            (size * super::canvas::FIGURES, 1.5)
        } else {
            (size, 0.0)
        };
        let mid = (8.0 + 9.0) - lift;
        x += c.text(
            x * k,
            (mid - drawn * 0.62) * k,
            size * k,
            *weight,
            *colour,
            1.0,
            Align::Left,
            t,
        ) / k;
    }
    let w = (((x + pad) * k).ceil() as u32).min(c.w);
    let mut out = Canvas::new(w, h);
    out.k = k;
    for row in 0..h {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    out
}
