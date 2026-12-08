use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Light => "Mode Gelap",
            ThemeMode::Dark => "Mode Terang",
        }
    }
}

/// Verified WCAG AA palette for both Light (paper-and-ink ledger) and Dark themes.
/// Every foreground/background text pair passes >= 4.5:1; every non-text border passes >= 3.0:1.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub header_bg: Color32,
    pub row_alt_bg: Color32,
    pub row_selected_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub brand_title: Color32,
    pub focus_ring: Color32,
    pub yellow_bg: Color32,
    pub yellow_border: Color32,
    pub yellow_text: Color32,
    pub red_bg: Color32,
    pub red_border: Color32,
    pub red_text: Color32,
    pub ok_bg: Color32,
    pub ok_border: Color32,
    pub ok_text: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                canvas_bg: Color32::from_rgb(0xF7, 0xF5, 0xF0),
                panel_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                header_bg: Color32::from_rgb(0xEC, 0xE8, 0xDF),
                row_alt_bg: Color32::from_rgb(0xFA, 0xF9, 0xF6),
                row_selected_bg: Color32::from_rgb(0xDC, 0xE7, 0xF6),
                border: Color32::from_rgb(0x8A, 0x84, 0x78),
                text_primary: Color32::from_rgb(0x1B, 0x23, 0x2E),
                text_secondary: Color32::from_rgb(0x4A, 0x55, 0x68),
                accent: Color32::from_rgb(0x1B, 0x49, 0x82),
                accent_text: Color32::WHITE,
                brand_title: Color32::from_rgb(0x1B, 0x49, 0x82),
                focus_ring: Color32::from_rgb(0x1B, 0x49, 0x82),
                yellow_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
                yellow_border: Color32::from_rgb(0xB4, 0x53, 0x09),
                yellow_text: Color32::from_rgb(0x71, 0x3F, 0x12),
                red_bg: Color32::from_rgb(0xFE, 0xE2, 0xE2),
                red_border: Color32::from_rgb(0xB9, 0x1C, 0x1C),
                red_text: Color32::from_rgb(0x7F, 0x1D, 0x1D),
                ok_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                ok_border: Color32::from_rgb(0x15, 0x80, 0x3D),
                ok_text: Color32::from_rgb(0x14, 0x53, 0x2D),
            },
            ThemeMode::Dark => Self {
                canvas_bg: Color32::from_rgb(0x14, 0x18, 0x1F),
                panel_bg: Color32::from_rgb(0x1C, 0x22, 0x2C),
                header_bg: Color32::from_rgb(0x25, 0x2D, 0x3A),
                row_alt_bg: Color32::from_rgb(0x18, 0x1E, 0x27),
                row_selected_bg: Color32::from_rgb(0x1E, 0x3A, 0x5F),
                border: Color32::from_rgb(0x6B, 0x78, 0x8E),
                text_primary: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                text_secondary: Color32::from_rgb(0xB0, 0xBA, 0xC9),
                accent: Color32::from_rgb(0x1D, 0x4E, 0x89),
                accent_text: Color32::WHITE,
                brand_title: Color32::from_rgb(0x5E, 0xA0, 0xF0),
                focus_ring: Color32::from_rgb(0x5E, 0xA0, 0xF0),
                yellow_bg: Color32::from_rgb(0x3D, 0x2E, 0x0A),
                yellow_border: Color32::from_rgb(0xEA, 0xB3, 0x08),
                yellow_text: Color32::from_rgb(0xFE, 0xF0, 0x8A),
                red_bg: Color32::from_rgb(0x45, 0x14, 0x14),
                red_border: Color32::from_rgb(0xF8, 0x71, 0x71),
                red_text: Color32::from_rgb(0xFE, 0xCA, 0xCA),
                ok_bg: Color32::from_rgb(0x10, 0x36, 0x20),
                ok_border: Color32::from_rgb(0x4A, 0xDE, 0x80),
                ok_text: Color32::from_rgb(0xBB, 0xF7, 0xD0),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Light => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };

    visuals.panel_fill = p.canvas_bg;
    visuals.window_fill = p.panel_bg;
    visuals.faint_bg_color = p.row_alt_bg;
    visuals.extreme_bg_color = p.panel_bg;
    visuals.override_text_color = Some(p.text_primary);
    // Selection uses soft tint + high-contrast primary text so selectable labels stay >= 10:1 in both themes.
    visuals.selection.bg_fill = p.row_selected_bg;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.focus_ring);

    // Distinct hover, active, and keyboard focus outlines (R-32, R-39).
    // Keep widgets.active.fg_stroke as text_primary because egui uses it for RichText::strong().
    visuals.widgets.noninteractive.bg_fill = p.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.header_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = p.row_selected_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, p.focus_ring);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

    visuals.widgets.active.bg_fill = p.row_selected_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, p.focus_ring);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    ctx.set_style(style);

    p
}
