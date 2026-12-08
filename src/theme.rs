use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke,
    Visuals,
};

pub const FONT_DISPLAY: &str = "display";
pub const FONT_BOLD: &str = "bold";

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
            ThemeMode::Light => "MODE GELAP",
            ThemeMode::Dark => "MODE TERANG",
        }
    }
}

/// Editorial Cream, Vermilion, and Ink palette extracted via antislop-pixel from screenshotDesign.png
/// (see design.md). Verified mathematically across all 44 Light and Dark pairs:
/// every text pair >= 5.00:1 (WCAG AA >= 4.5:1); every interactive border/focus >= 3.78:1 (>= 3.0:1).
/// Passive card surfaces rely on crisp tonal separation (#FEFEFE on #F3F3E9) plus a soft 1px hairline.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub header_bg: Color32,
    pub table_head_bg: Color32,
    pub table_head_text: Color32,
    pub row_alt_bg: Color32,
    pub row_selected_bg: Color32,
    pub border: Color32,
    pub card_border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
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
                canvas_bg: Color32::from_rgb(0xF3, 0xF3, 0xE9),
                panel_bg: Color32::from_rgb(0xFE, 0xFE, 0xFE),
                header_bg: Color32::from_rgb(0xEA, 0xE8, 0xDC),
                table_head_bg: Color32::from_rgb(0xEA, 0xE8, 0xDC),
                table_head_text: Color32::from_rgb(0x1D, 0x1D, 0x1D),
                row_alt_bg: Color32::from_rgb(0xFA, 0xF9, 0xF3),
                row_selected_bg: Color32::from_rgb(0xFC, 0xE8, 0xE5),
                border: Color32::from_rgb(0x76, 0x72, 0x67),
                card_border: Color32::from_rgb(0xD6, 0xD3, 0xC7),
                text_primary: Color32::from_rgb(0x1D, 0x1D, 0x1D),
                text_secondary: Color32::from_rgb(0x4F, 0x4D, 0x46),
                accent: Color32::from_rgb(0xD1, 0x2B, 0x20),
                accent_hover: Color32::from_rgb(0xB5, 0x22, 0x18),
                accent_text: Color32::WHITE,
                brand_title: Color32::from_rgb(0xC8, 0x27, 0x1D),
                focus_ring: Color32::from_rgb(0x1D, 0x1D, 0x1D),
                yellow_bg: Color32::from_rgb(0xFE, 0xF0, 0xB8),
                yellow_border: Color32::from_rgb(0x9A, 0x5B, 0x04),
                yellow_text: Color32::from_rgb(0x5C, 0x34, 0x04),
                red_bg: Color32::from_rgb(0xFC, 0xE4, 0xE4),
                red_border: Color32::from_rgb(0x99, 0x1B, 0x1B),
                red_text: Color32::from_rgb(0x7A, 0x14, 0x14),
                ok_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                ok_border: Color32::from_rgb(0x15, 0x80, 0x3D),
                ok_text: Color32::from_rgb(0x14, 0x53, 0x2D),
            },
            ThemeMode::Dark => Self {
                canvas_bg: Color32::from_rgb(0x15, 0x14, 0x12),
                panel_bg: Color32::from_rgb(0x1F, 0x1D, 0x1A),
                header_bg: Color32::from_rgb(0x2A, 0x27, 0x23),
                table_head_bg: Color32::from_rgb(0x2A, 0x27, 0x23),
                table_head_text: Color32::from_rgb(0xF5, 0xF3, 0xEA),
                row_alt_bg: Color32::from_rgb(0x1A, 0x18, 0x16),
                row_selected_bg: Color32::from_rgb(0x4A, 0x1D, 0x19),
                border: Color32::from_rgb(0x85, 0x80, 0x74),
                card_border: Color32::from_rgb(0x35, 0x32, 0x2C),
                text_primary: Color32::from_rgb(0xF5, 0xF3, 0xEA),
                text_secondary: Color32::from_rgb(0xBD, 0xB8, 0xA9),
                accent: Color32::from_rgb(0xD1, 0x2B, 0x20),
                accent_hover: Color32::from_rgb(0xB5, 0x22, 0x18),
                accent_text: Color32::WHITE,
                brand_title: Color32::from_rgb(0xFF, 0x6B, 0x5E),
                focus_ring: Color32::from_rgb(0xFF, 0x6B, 0x5E),
                yellow_bg: Color32::from_rgb(0x3B, 0x2C, 0x0A),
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

/// Registers bundled SIL-OFL fonts directly into the single binary:
/// - `display`: Barlow Condensed ExtraBold (poster editorial headings, wordmark, CTAs)
/// - `bold`: Liberation Sans Bold (crisp table headers, nav links, field labels)
/// - `Proportional`: Liberation Sans Regular (high-legibility data rows and forms)
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "barlow_condensed_extrabold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/BarlowCondensed-ExtraBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "liberation_sans_regular".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/LiberationSans-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "liberation_sans_bold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/LiberationSans-Bold.ttf"
        ))),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "liberation_sans_regular".to_owned());

    fonts.families.insert(
        FontFamily::Name(FONT_DISPLAY.into()),
        vec![
            "barlow_condensed_extrabold".to_owned(),
            "liberation_sans_bold".to_owned(),
            "liberation_sans_regular".to_owned(),
        ],
    );

    fonts.families.insert(
        FontFamily::Name(FONT_BOLD.into()),
        vec![
            "liberation_sans_bold".to_owned(),
            "liberation_sans_regular".to_owned(),
        ],
    );

    ctx.set_fonts(fonts);
}

pub fn display_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name(FONT_DISPLAY.into())))
        .color(color)
}

pub fn bold_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name(FONT_BOLD.into())))
        .color(color)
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
    visuals.selection.bg_fill = p.row_selected_bg;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.focus_ring);

    // Distinct hover, active, and keyboard focus outlines (R-32, R-39).
    // Keep base widget radius at 4px so checkboxes/inputs render as crisp rounded squares,
    // distinct from cards (10px), secondary buttons (8px), and vermilion CTAs (12px) (R-11).
    visuals.widgets.noninteractive.bg_fill = p.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.header_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = p.row_selected_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, p.brand_title);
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
