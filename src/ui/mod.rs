pub mod letter_panel;
pub mod pdf_viewer;
pub mod table;

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Stroke};

use crate::state::FieldValidation;
use crate::theme::{bold_text, display_text, Palette};

#[derive(Debug, Clone, Copy)]
pub enum Tone {
    Yellow,
    Red,
    Ok,
    Neutral,
}

/// Clean white editorial card sitting on the warm cream canvas (#FEFEFE on #F3F3E9).
/// Uses crisp tonal separation and a light 1px warm-sand hairline rather than heavy dark boxes.
pub fn editorial_card(palette: &Palette, margin: Margin) -> Frame {
    Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.card_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(margin)
}

/// Bold condensed uppercase section title in signature vermilion.
pub fn section_heading(ui: &mut egui::Ui, palette: &Palette, title: &str) {
    ui.label(display_text(title.to_uppercase(), 16.5_f32, palette.brand_title));
}

pub fn status_chip(ui: &mut egui::Ui, palette: &Palette, tone: Tone, text: &str) {
    let (bg, border, fg) = match tone {
        Tone::Yellow => (palette.yellow_bg, palette.yellow_border, palette.yellow_text),
        Tone::Red => (palette.red_bg, palette.red_border, palette.red_text),
        Tone::Ok => (palette.ok_bg, palette.ok_border, palette.ok_text),
        Tone::Neutral => (palette.header_bg, palette.border, palette.text_primary),
    };

    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(bold_text(text, 11.0_f32, fg));
        });
}

pub fn validation_tone(v: FieldValidation) -> Tone {
    match v {
        FieldValidation::Pending => Tone::Yellow,
        FieldValidation::Confirmed => Tone::Ok,
        FieldValidation::Mismatch => Tone::Red,
    }
}

pub fn validation_colors(palette: &Palette, v: FieldValidation) -> (Color32, Color32, Color32) {
    match v {
        FieldValidation::Pending => (palette.yellow_bg, palette.yellow_border, palette.yellow_text),
        FieldValidation::Confirmed => (palette.ok_bg, palette.ok_border, palette.ok_text),
        FieldValidation::Mismatch => (palette.red_bg, palette.red_border, palette.red_text),
    }
}

/// Signature vermilion rounded-rectangle CTA echoing the "BOOK NOW" button in screenshotDesign.png.
pub fn primary_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let fill = if enabled {
        palette.accent
    } else {
        palette.header_bg
    };
    let fg = if enabled {
        palette.accent_text
    } else {
        palette.text_secondary
    };
    let stroke = if enabled {
        Stroke::new(1.5_f32, palette.accent_hover)
    } else {
        Stroke::new(1.0_f32, palette.border)
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(bold_text(label.to_uppercase(), 12.5_f32, fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(12))
            .min_size(egui::vec2(0.0_f32, 34.0_f32)),
    )
}

/// Calm parchment secondary button so the vermilion CTA stays the single focal accent.
pub fn secondary_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let fg = if enabled {
        palette.text_primary
    } else {
        palette.text_secondary
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(bold_text(label, 12.0_f32, fg))
            .fill(palette.header_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(0.0_f32, 32.0_f32)),
    )
}

/// Flat editorial top-bar nav link (like PRICING / ABOUT US / SERVICES in screenshotDesign.png).
/// Active tab adds a crisp bottom underline bar and ink weight so state never relies on color alone.
pub fn nav_link_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    active: bool,
) -> bool {
    let text_color = if active {
        palette.text_primary
    } else {
        palette.brand_title
    };
    let resp = ui.add(
        egui::Button::new(bold_text(label.to_uppercase(), 13.0_f32, text_color))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(0.0_f32, 30.0_f32)),
    );

    if active {
        let rect = resp.rect;
        let y = rect.bottom() - 1.5_f32;
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + 8.0_f32, y),
                egui::pos2(rect.right() - 8.0_f32, y),
            ],
            Stroke::new(3.0_f32, palette.accent),
        );
    } else if resp.hovered() {
        let rect = resp.rect;
        let y = rect.bottom() - 1.5_f32;
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + 8.0_f32, y),
                egui::pos2(rect.right() - 8.0_f32, y),
            ],
            Stroke::new(1.5_f32, palette.brand_title),
        );
    }

    resp.clicked()
}
