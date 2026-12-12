//! How the performance panels look, from the settings menu (live) or the
//! start (`LARP_PANEL_*`, set by `larp run` from the menu's file): the corner
//! the small and medium panels sit in, how dark the shade behind the panels
//! is, and which of their parts show.

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

/// A part of the panels that can be hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The frame time and the 1 % low after the rate (small).
    SmallDetail = 0,
    /// The average rate since the panel opened (small). Off unless asked for.
    Average = 1,
}

/// Each part's start variable and key in the menu's file.
pub const PARTS: [(Part, &str); 2] = [(Part::SmallDetail, "panel_small_detail"), (Part::Average, "panel_average")];

const UNREAD: u32 = u32::MAX;
/// The hidden parts, a bit each ([`UNREAD`] until the start was read).
static HIDDEN: AtomicU32 = AtomicU32::new(UNREAD);
/// The corner: bit 0 the right side, bit 1 the bottom (`u8::MAX` unread).
static CORNER: AtomicU8 = AtomicU8::new(u8::MAX);
/// The shade's strength in percent (`u8::MAX` unread).
static OPACITY: AtomicU8 = AtomicU8::new(u8::MAX);
/// The background's colour, an index into [`COLOURS`] (`u8::MAX` unread).
static COLOUR: AtomicU8 = AtomicU8::new(u8::MAX);

/// The background's colours by their keys in the menu's file, black first (the default); each at
/// its corners (top left, top right, bottom left, bottom right): a little lighter at the top right.
pub const COLOURS: [(&str, [[f32; 3]; 4]); 10] = [
    ("black", [[11.0, 8.0, 9.0], [28.0, 17.0, 20.0], [11.0, 8.0, 9.0], [19.0, 12.0, 14.0]]),
    ("plum", [[90.0, 46.0, 99.0], [146.0, 77.0, 138.0], [69.0, 36.0, 86.0], [91.0, 37.0, 101.0]]),
    ("graphite", [[38.0, 40.0, 44.0], [62.0, 65.0, 70.0], [30.0, 32.0, 35.0], [44.0, 46.0, 50.0]]),
    ("navy", [[14.0, 24.0, 58.0], [32.0, 52.0, 104.0], [10.0, 18.0, 44.0], [18.0, 30.0, 70.0]]),
    ("petrol", [[8.0, 50.0, 60.0], [18.0, 88.0, 100.0], [6.0, 38.0, 46.0], [10.0, 58.0, 68.0]]),
    ("forest", [[16.0, 52.0, 30.0], [34.0, 90.0, 52.0], [12.0, 40.0, 22.0], [20.0, 58.0, 34.0]]),
    ("wine", [[76.0, 14.0, 30.0], [124.0, 30.0, 52.0], [58.0, 10.0, 22.0], [86.0, 18.0, 34.0]]),
    ("violet", [[52.0, 26.0, 96.0], [90.0, 52.0, 150.0], [40.0, 18.0, 76.0], [60.0, 30.0, 106.0]]),
    ("brown", [[64.0, 40.0, 22.0], [104.0, 70.0, 42.0], [50.0, 30.0, 16.0], [72.0, 46.0, 26.0]]),
    ("midnight", [[10.0, 12.0, 30.0], [26.0, 30.0, 64.0], [6.0, 8.0, 22.0], [14.0, 16.0, 38.0]]),
];

/// The background's colour at its corners.
pub fn background() -> [[f32; 3]; 4] {
    let mut i = COLOUR.load(Ordering::Relaxed);
    if i == u8::MAX {
        let wanted = var("panel_color").unwrap_or_default();
        i = COLOURS.iter().position(|c| c.0 == wanted.trim()).unwrap_or(0) as u8;
        COLOUR.store(i, Ordering::Relaxed);
    }
    if i == 0 {
        return theme().bg;
    }
    COLOURS[usize::from(i).min(COLOURS.len() - 1)].1
}

/// Overlay colour palette derived from `LARP_OVERLAY_THEME` (matching the launcher).
#[derive(Clone, Copy)]
pub struct OverlayTheme {
    pub bg: [[f32; 3]; 4],
    pub heading: [u8; 3],
    pub text: [u8; 3],
    pub dim: [u8; 3],
    pub accent: [u8; 3],
    pub warn: [u8; 3],
    pub ok: [u8; 3],
    pub danger: [u8; 3],
    pub selected: [u8; 3],
    pub rule: [u8; 3],
}

fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

fn bg_from_rgb(base: [u8; 3], surface: [u8; 3]) -> [[f32; 3]; 4] {
    let f = |c: [u8; 3]| [f32::from(c[0]), f32::from(c[1]), f32::from(c[2])];
    let mid = [
        ((u16::from(base[0]) + u16::from(surface[0])) / 2) as u8,
        ((u16::from(base[1]) + u16::from(surface[1])) / 2) as u8,
        ((u16::from(base[2]) + u16::from(surface[2])) / 2) as u8,
    ];
    [f(base), f(surface), f(base), f(mid)]
}

fn preset_theme(name: &str) -> OverlayTheme {
    match name {
        "ember" => OverlayTheme {
            bg: bg_from_rgb([12, 11, 10], [28, 25, 23]),
            heading: [245, 242, 238],
            text: [232, 224, 216],
            dim: [168, 159, 150],
            accent: [249, 115, 22],
            warn: [251, 191, 36],
            ok: [74, 222, 128],
            danger: [248, 113, 113],
            selected: [67, 42, 24],
            rule: [42, 37, 34],
        },
        "obsidian" => OverlayTheme {
            bg: bg_from_rgb([12, 12, 12], [24, 24, 24]),
            heading: [245, 245, 245],
            text: [228, 228, 228],
            dim: [163, 163, 163],
            accent: [212, 212, 212],
            warn: [251, 191, 36],
            ok: [127, 166, 138],
            danger: [191, 117, 117],
            selected: [48, 48, 48],
            rule: [38, 38, 38],
        },
        "zinc" => OverlayTheme {
            bg: bg_from_rgb([24, 24, 27], [39, 39, 44]),
            heading: [244, 244, 246],
            text: [224, 224, 230],
            dim: [161, 161, 170],
            accent: [161, 161, 196],
            warn: [251, 191, 36],
            ok: [126, 166, 141],
            danger: [194, 120, 124],
            selected: [56, 56, 66],
            rule: [50, 50, 58],
        },
        // Paper / Chalk still sit over game frames, so keep dark translucent backing with their crisp accents.
        "paper" | "chalk" => OverlayTheme {
            bg: bg_from_rgb([20, 20, 19], [38, 37, 35]),
            heading: [247, 246, 243],
            text: [232, 230, 224],
            dim: [181, 176, 166],
            accent: [222, 219, 212],
            warn: [251, 191, 36],
            ok: [127, 186, 142],
            danger: [212, 116, 116],
            selected: [64, 62, 58],
            rule: [72, 70, 65],
        },
        _ => OverlayTheme {
            bg: bg_from_rgb([11, 8, 9], [28, 17, 20]),
            heading: [250, 245, 246],
            text: [236, 224, 227],
            dim: [191, 165, 170],
            accent: [251, 113, 133],
            warn: [251, 191, 36],
            ok: [74, 222, 128],
            danger: [239, 35, 60],
            selected: [76, 22, 32],
            rule: [49, 27, 32],
        },
    }
}

/// Active overlay theme parsed once from `LARP_OVERLAY_THEME`.
pub fn theme() -> &'static OverlayTheme {
    static THEME: std::sync::OnceLock<OverlayTheme> = std::sync::OnceLock::new();
    THEME.get_or_init(|| {
        let raw = var("overlay_theme").unwrap_or_else(|| "xeisport".to_owned());
        let mut parts = raw.split(';');
        let preset_name = parts.next().unwrap_or("xeisport").trim().to_ascii_lowercase();
        let mut t = preset_theme(&preset_name);
        let mut bg_base: Option<[u8; 3]> = None;
        let mut bg_surf: Option<[u8; 3]> = None;
        for kv in parts {
            let Some((k, v)) = kv.split_once('=') else { continue };
            let Some(rgb) = parse_hex_rgb(v) else { continue };
            match k.trim() {
                "bg" => bg_base = Some(rgb),
                "surface" => bg_surf = Some(rgb),
                "fg" => {
                    t.heading = rgb;
                    t.text = rgb;
                }
                "fg-muted" => t.dim = rgb,
                "accent" => t.accent = rgb,
                "ok" => t.ok = rgb,
                "danger" => t.danger = rgb,
                "border" => t.rule = rgb,
                _ => {}
            }
        }
        if let (Some(b), Some(s)) = (bg_base, bg_surf) {
            t.bg = bg_from_rgb(b, s);
        } else if let Some(b) = bg_base {
            t.bg = bg_from_rgb(b, b);
        }
        t
    })
}


fn var(key: &str) -> Option<String> {
    std::env::var(format!("LARP_{}", key.to_ascii_uppercase())).ok().filter(|v| !v.trim().is_empty())
}

fn corner_of(value: &str) -> u8 {
    match value.trim() {
        "top-right" | "right" => 1,
        "bottom-left" => 2,
        "bottom-right" => 3,
        _ => 0,
    }
}

fn opacity_of(value: &str) -> u8 {
    value.trim().parse::<u32>().map_or(50, |p| p.min(100) as u8)
}

fn off(value: &str) -> bool {
    matches!(value.trim(), "0" | "off" | "false")
}

fn hidden() -> u32 {
    let h = HIDDEN.load(Ordering::Acquire);
    if h != UNREAD {
        return h;
    }
    let read = PARTS.iter().fold(0, |acc, (part, key)| {
        let bit = 1 << *part as u32;
        match var(key) {
            Some(v) if off(&v) => acc | bit,
            // The average is opt-in: absent means hidden.
            None if *part == Part::Average => acc | bit,
            _ => acc,
        }
    });
    let _ = HIDDEN.compare_exchange(UNREAD, read, Ordering::AcqRel, Ordering::Acquire);
    HIDDEN.load(Ordering::Acquire)
}

/// Whether `part` shows.
pub fn shows(part: Part) -> bool {
    hidden() & 1 << part as u32 == 0
}

/// The corner: whether it is on the right, and whether at the bottom.
pub fn sides() -> (bool, bool) {
    let mut c = CORNER.load(Ordering::Relaxed);
    if c == u8::MAX {
        c = corner_of(&var("panel_corner").unwrap_or_default());
        CORNER.store(c, Ordering::Relaxed);
    }
    (c & 1 != 0, c & 2 != 0)
}

/// The shade's strength behind the panels, 0 to 1.
pub fn opacity() -> f32 {
    let mut p = OPACITY.load(Ordering::Relaxed);
    if p == u8::MAX {
        p = var("panel_opacity").map_or(50, |v| opacity_of(&v));
        OPACITY.store(p, Ordering::Relaxed);
    }
    f32::from(p) / 100.0
}

/// The panels' size and their letters' size, in percent (`u8::MAX` unread).
static SCALE: AtomicU8 = AtomicU8::new(u8::MAX);

fn percent(at: &AtomicU8, key: &str) -> f32 {
    let mut p = at.load(Ordering::Relaxed);
    if p == u8::MAX {
        p = var(key).and_then(|v| v.trim().parse::<u32>().ok()).map_or(100, |v| v.clamp(50, 200) as u8);
        at.store(p, Ordering::Relaxed);
    }
    f32::from(p) / 100.0
}

/// How much larger (or smaller) the panels are drawn than their own size.
pub fn scale() -> f32 {
    percent(&SCALE, "panel_scale")
}

/// Sets an option of the panels by its key in the menu's file, at once.
/// False if the key is not one of theirs.
pub fn set(key: &str, value: &str) -> bool {
    match key {
        "panel_corner" => CORNER.store(corner_of(value), Ordering::Relaxed),
        "panel_opacity" => OPACITY.store(opacity_of(value), Ordering::Relaxed),
        "panel_scale" => SCALE.store(value.trim().parse::<u32>().map_or(100, |v| v.clamp(50, 200)) as u8, Ordering::Relaxed),
        "panel_color" => COLOUR.store(COLOURS.iter().position(|c| c.0 == value.trim()).unwrap_or(0) as u8, Ordering::Relaxed),
        _ => {
            let Some(&(part, _)) = PARTS.iter().find(|(_, k)| *k == key) else { return false };
            let bit = 1 << part as u32;
            let now = hidden();
            let _ = HIDDEN.compare_exchange(now, if off(value) { now | bit } else { now & !bit }, Ordering::AcqRel, Ordering::Acquire);
        }
    }
    true
}

/// Where a box `(w, h)` goes in an output `(width, height)`: in the corner,
/// `margin` from its edges (at the edge where it does not fit).
pub(crate) fn place((w, h): (u32, u32), (width, height): (u32, u32), margin: u32) -> (u32, u32) {
    let (right, bottom) = sides();
    let (room_x, room_y) = (width.saturating_sub(w), height.saturating_sub(h));
    let x = if right { room_x.saturating_sub(margin) } else { margin.min(room_x) };
    let y = if bottom { room_y.saturating_sub(margin) } else { margin.min(room_y) };
    (x, y)
}
