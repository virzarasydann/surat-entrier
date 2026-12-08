pub mod letter_panel;
pub mod pdf_viewer;
pub mod table;

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke};

use crate::state::FieldValidation;
use crate::theme::Palette;

#[derive(Debug, Clone, Copy)]
pub enum Tone {
    Yellow,
    Red,
    Ok,
    Neutral,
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
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).small().strong());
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
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).color(fg).strong())
            .fill(fill)
            .stroke(Stroke::new(
                1.0_f32,
                if enabled { palette.accent } else { palette.border },
            )),
    )
}
