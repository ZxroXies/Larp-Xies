use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    Pos2, Rect, Stroke, TextureHandle, TextureOptions,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn pink() -> Color32 {
    Color32::from_rgb(255, 64, 154)
}
pub fn orange() -> Color32 {
    Color32::from_rgb(255, 158, 82)
}
pub fn cyan() -> Color32 {
    Color32::from_rgb(104, 232, 255)
}
pub fn green() -> Color32 {
    Color32::from_rgb(104, 232, 164)
}
pub fn text() -> Color32 {
    Color32::from_rgb(246, 243, 250)
}
pub fn muted() -> Color32 {
    Color32::from_rgb(178, 170, 194)
}
pub fn deep() -> Color32 {
    Color32::from_rgba_premultiplied(13, 10, 19, 224)
}
pub fn glass() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_premultiplied(14, 11, 21, 238))
        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(22)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
}
pub fn card() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_premultiplied(10, 8, 15, 225))
        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(16)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for path in [
        "C:/Windows/Fonts/bahnschrift.ttf",
        "C:/Windows/Fonts/segoeuib.ttf",
        "C:/Windows/Fonts/arialbd.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("display".to_owned(), FontData::from_owned(bytes).into());
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(0, "display".to_owned());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(text());
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = deep();
    visuals.extreme_bg_color = Color32::from_rgb(8, 7, 11);
    visuals.faint_bg_color = Color32::from_rgba_premultiplied(255, 255, 255, 8);
    visuals.selection.bg_fill = pink();
    visuals.selection.stroke = Stroke::new(1.0_f32, text());
    visuals.hyperlink_color = cyan();
    visuals.warn_fg_color = orange();
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgba_premultiplied(22, 18, 30, 200);
    visuals.widgets.inactive.bg_fill = Color32::from_rgba_premultiplied(32, 27, 42, 210);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgba_premultiplied(26, 22, 34, 190);
    visuals.widgets.hovered.bg_fill = Color32::from_rgba_premultiplied(55, 44, 66, 230);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgba_premultiplied(45, 36, 56, 220);
    visuals.widgets.active.bg_fill = pink();
    visuals.widgets.active.weak_bg_fill = pink();
    visuals.widgets.open.bg_fill = Color32::from_rgba_premultiplied(45, 36, 56, 230);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 26.0;
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(28.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(11.0, FontFamily::Proportional),
    );
    ctx.set_style(style);
}

const EMBEDDED_LOGO: &[u8] = include_bytes!("../assets/xeis.png");
const EMBEDDED_FULL_LOGO: &[u8] = include_bytes!("../assets/xeis-full.png");
const EMBEDDED_BACKGROUND: &[u8] = include_bytes!("../assets/xeis-bg.jpg");
const EMBEDDED_SAVE: &[u8] = include_bytes!("../assets/xeis-save.png");

pub struct Backgrounds {
    pub logo: Option<TextureHandle>,
    pub full_logo: Option<TextureHandle>,
    paths: Vec<PathBuf>,
    current: Option<TextureHandle>,
    next: Option<TextureHandle>,
    fallback: Option<TextureHandle>,
    current_idx: usize,
    next_idx: usize,
    last_switch: f64,
    fade_start: Option<f64>,
}

impl Backgrounds {
    pub fn new(ctx: &egui::Context, assets_dir: &Path) -> Self {
        let logo = external_texture(ctx, assets_dir, "logos/symbol_logo.png", 512, "logo")
            .or_else(|| load_texture_bytes(ctx, EMBEDDED_LOGO, 512, "embedded-logo"));
        let full_logo = external_texture(
            ctx,
            assets_dir,
            "logos/full_size_logo.png",
            1024,
            "full-logo",
        )
        .or_else(|| load_texture_bytes(ctx, EMBEDDED_FULL_LOGO, 1024, "embedded-full-logo"));
        let mut paths: Vec<PathBuf> = if assets_dir.as_os_str().is_empty() {
            Vec::new()
        } else {
            std::fs::read_dir(assets_dir.join("backgrounds"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
                })
                .collect()
        };
        paths.sort();

        let fallback = load_texture_bytes(ctx, EMBEDDED_BACKGROUND, 1600, "embedded-bg");
        let mut bg = Self {
            logo,
            full_logo,
            paths,
            current: None,
            next: None,
            fallback,
            current_idx: 0,
            next_idx: 1,
            last_switch: 0.0,
            fade_start: None,
        };
        bg.load_current(ctx);
        if bg.current.is_none() {
            bg.current = bg.fallback.clone();
        }
        bg
    }

    fn load_current(&mut self, ctx: &egui::Context) {
        if self.paths.is_empty() {
            return;
        }
        for offset in 0..self.paths.len() {
            let idx = (self.current_idx + offset) % self.paths.len();
            if let Some(texture) = load_texture(ctx, &self.paths[idx], 1600, "bg") {
                self.current = Some(texture);
                self.current_idx = idx;
                self.next_idx = (idx + 1) % self.paths.len();
                return;
            }
        }
    }

    fn load_next(&mut self, ctx: &egui::Context, now: f64) -> bool {
        if self.paths.is_empty() {
            return false;
        }
        for offset in 0..self.paths.len() {
            let idx = (self.next_idx + offset) % self.paths.len();
            if let Some(texture) = load_texture(ctx, &self.paths[idx], 1600, "bg-next") {
                self.next = Some(texture);
                self.next_idx = idx;
                self.fade_start = Some(now);
                return true;
            }
        }
        false
    }

    pub fn update(&mut self, ctx: &egui::Context, now: f64) {
        if self.current.is_none() {
            self.load_current(ctx);
            if self.current.is_none() {
                self.current = self.fallback.clone();
            }
            self.last_switch = now;
        }
        if self.next.is_none() && self.fade_start.is_none() && now - self.last_switch >= 9.0 {
            if !self.load_next(ctx, now) {
                self.last_switch = now;
            }
        }
        if let Some(start) = self.fade_start {
            if now - start >= 1.25 {
                self.current = self.next.take();
                self.current_idx = self.next_idx;
                self.next_idx = (self.next_idx + 1) % self.paths.len().max(1);
                self.fade_start = None;
                self.last_switch = now;
            }
        }
        if self.next.is_some() || self.fade_start.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(900));
        }
    }

    pub fn draw(&self, ctx: &egui::Context) {
        // Same background layer as the panels: painted first, so the panels stay above it.
        let painter = ctx.layer_painter(egui::LayerId::background());
        let rect = ctx.screen_rect();
        if let Some(current) = &self.current {
            painter.image(
                current.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            if let Some(next) = &self.next {
                let alpha = self
                    .fade_start
                    .map(|start| {
                        let now = ctx.input(|i| i.time);
                        ((now - start) / 1.25).clamp(0.0, 1.0)
                    })
                    .unwrap_or(0.0);
                painter.image(
                    next.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_white_alpha((alpha * 255.0) as u8),
                );
            }
        } else {
            for i in 0..28 {
                let t = i as f32 / 27.0;
                let color = lerp(
                    Color32::from_rgb(28, 16, 42),
                    Color32::from_rgb(120, 52, 42),
                    t,
                );
                let y = rect.top() + rect.height() * t;
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(rect.left(), y),
                        Pos2::new(rect.right(), y + rect.height() / 27.0 + 1.0),
                    ),
                    CornerRadius::ZERO,
                    color,
                );
            }
        }
        for i in 0..26 {
            let t = i as f32 / 25.0;
            let alpha = (34.0 + 205.0 * t) as u8;
            let y = rect.top() + rect.height() * t;
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(rect.left(), y),
                    Pos2::new(rect.right(), y + rect.height() / 25.0 + 1.0),
                ),
                CornerRadius::ZERO,
                Color32::from_black_alpha(alpha),
            );
        }
    }
}

fn external_texture(
    ctx: &egui::Context,
    assets_dir: &Path,
    relative: &str,
    max_width: u32,
    name: &str,
) -> Option<TextureHandle> {
    if assets_dir.as_os_str().is_empty() {
        return None;
    }
    load_texture(ctx, &assets_dir.join(relative), max_width, name)
}

pub(crate) fn embedded_save_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    load_texture_bytes(ctx, EMBEDDED_SAVE, 900, "embedded-save")
}

pub(crate) fn load_texture(
    ctx: &egui::Context,
    path: &Path,
    max_width: u32,
    name: &str,
) -> Option<TextureHandle> {
    let image = image::open(path).ok()?;
    texture_from_image(ctx, image, max_width, name)
}

fn load_texture_bytes(
    ctx: &egui::Context,
    bytes: &[u8],
    max_width: u32,
    name: &str,
) -> Option<TextureHandle> {
    let image = image::load_from_memory(bytes).ok()?;
    texture_from_image(ctx, image, max_width, name)
}

fn texture_from_image(
    ctx: &egui::Context,
    image: image::DynamicImage,
    max_width: u32,
    name: &str,
) -> Option<TextureHandle> {
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    let scale = (max_width as f32 / width as f32).min(1.0);
    let new_width = (width as f32 * scale).max(1.0) as u32;
    let new_height = (height as f32 * scale).max(1.0) as u32;
    let resized = if scale < 1.0 {
        image::imageops::resize(&rgba, new_width, new_height, image::imageops::FilterType::Triangle)
    } else {
        rgba
    };
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [new_width as usize, new_height as usize],
        resized.as_raw(),
    );
    Some(ctx.load_texture(name, color, TextureOptions::LINEAR))
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_art_decodes() {
        for bytes in [
            super::EMBEDDED_LOGO,
            super::EMBEDDED_FULL_LOGO,
            super::EMBEDDED_BACKGROUND,
            super::EMBEDDED_SAVE,
        ] {
            let image = image::load_from_memory(bytes).expect("embedded art must be a valid image");
            assert!(image.width() > 0 && image.height() > 0);
        }
    }
}
