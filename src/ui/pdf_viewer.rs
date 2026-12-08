use std::path::{Path, PathBuf};

use eframe::egui::{self, ColorImage, CornerRadius, Frame, Margin, RichText, Stroke, TextureHandle, TextureOptions};
use surat_core::pdf_render::{pdf_page_count, render_pdf_page};

use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewerTab {
    #[default]
    RenderedPdf,
    ExtractedText,
}

struct CachedPage {
    path: PathBuf,
    page_index: usize,
    scale_percent: u32,
    texture: TextureHandle,
}

/// In-app PDF viewer powered by pure-Rust `hayro` (`surat_core::pdf_render`).
/// Caches only the single currently visible page (never the entire document).
pub struct PdfViewerState {
    pub active_tab: ViewerTab,
    current_path: Option<PathBuf>,
    page_count: usize,
    current_page: usize,
    scale_percent: u32,
    fit_width: bool,
    cached: Option<CachedPage>,
    last_error: Option<String>,
}

impl Default for PdfViewerState {
    fn default() -> Self {
        Self {
            active_tab: ViewerTab::RenderedPdf,
            current_path: None,
            page_count: 0,
            current_page: 0,
            scale_percent: 150,
            fit_width: true,
            cached: None,
            last_error: None,
        }
    }
}

impl PdfViewerState {
    pub fn zoom_in(&mut self) {
        self.fit_width = false;
        self.scale_percent = (self.scale_percent + 25).min(250);
    }

    pub fn zoom_out(&mut self) {
        self.fit_width = false;
        self.scale_percent = self.scale_percent.saturating_sub(25).max(50);
    }

    pub fn zoom_fit(&mut self) {
        self.fit_width = true;
        self.scale_percent = 150;
    }

    fn sync_document(&mut self, path: &Path, is_pdf: bool) {
        let changed = self
            .current_path
            .as_deref()
            .map(|p| p != path)
            .unwrap_or(true);
        if !changed {
            return;
        }
        self.current_path = Some(path.to_path_buf());
        self.current_page = 0;
        self.cached = None;
        self.last_error = None;
        if is_pdf {
            match pdf_page_count(path) {
                Ok(count) => {
                    self.page_count = count;
                    self.active_tab = ViewerTab::RenderedPdf;
                }
                Err(e) => {
                    self.page_count = 0;
                    self.last_error = Some(format!("Gagal memuat halaman PDF: {e}"));
                }
            }
        } else {
            self.page_count = 0;
            self.active_tab = ViewerTab::ExtractedText;
        }
    }

    fn ensure_page_rendered(&mut self, ctx: &egui::Context, path: &Path) {
        if self.page_count == 0 {
            return;
        }
        if let Some(c) = &self.cached {
            if c.path == path
                && c.page_index == self.current_page
                && c.scale_percent == self.scale_percent
            {
                return;
            }
        }

        let scale = (self.scale_percent as f32) / 100.0_f32;
        match render_pdf_page(path, self.current_page, scale) {
            Ok(rendered) => {
                let image = ColorImage::from_rgba_unmultiplied(
                    [rendered.width as usize, rendered.height as usize],
                    &rendered.rgba,
                );
                let texture = ctx.load_texture(
                    format!("pdf_page_{}_{}", self.current_page, self.scale_percent),
                    image,
                    TextureOptions::LINEAR,
                );
                self.cached = Some(CachedPage {
                    path: path.to_path_buf(),
                    page_index: self.current_page,
                    scale_percent: self.scale_percent,
                    texture,
                });
                self.last_error = None;
            }
            Err(e) => {
                self.cached = None;
                self.last_error = Some(format!("Gagal merender halaman PDF: {e}"));
            }
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        doc: Option<(&Path, &str, bool, &str)>,
    ) {
        let Some((path, filename, is_pdf, raw_text)) = doc else {
            self.current_path = None;
            self.cached = None;
            self.last_error = None;
            Frame::new()
                .fill(palette.panel_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("PDF tidak ditemukan")
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(4.0_f32);
                    ui.label(
                        RichText::new(
                            "Baris Excel terpilih belum berpasangan dengan file PDF/DOCX yang di-upload. Upload surat pasangannya di Step 1 atau pilih surat dari daftar di atas.",
                        )
                        .color(palette.text_secondary),
                    );
                });
            return;
        };

        self.sync_document(path, is_pdf);

        // Viewer toolbar
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(filename).strong().color(palette.text_primary));
            ui.separator();

            if is_pdf {
                ui.selectable_value(
                    &mut self.active_tab,
                    ViewerTab::RenderedPdf,
                    "Halaman PDF",
                );
            }
            ui.selectable_value(
                &mut self.active_tab,
                ViewerTab::ExtractedText,
                "Teks Ekstraksi",
            );

            if is_pdf && self.active_tab == ViewerTab::RenderedPdf && self.page_count > 0 {
                ui.separator();
                let can_prev = self.current_page > 0;
                let can_next = self.current_page + 1 < self.page_count;
                if ui.add_enabled(can_prev, egui::Button::new("Sebelumnya")).clicked() {
                    self.current_page -= 1;
                }
                ui.label(
                    RichText::new(format!(
                        "Hal {}/{}",
                        self.current_page + 1,
                        self.page_count
                    ))
                    .monospace()
                    .color(palette.text_secondary),
                );
                if ui.add_enabled(can_next, egui::Button::new("Berikutnya")).clicked() {
                    self.current_page += 1;
                }

                ui.separator();
                if ui.button("-").on_hover_text("Perkecil").clicked() {
                    self.zoom_out();
                }
                let zoom_label = if self.fit_width {
                    "Pas Lebar".to_string()
                } else {
                    format!("{}%", self.scale_percent)
                };
                if ui
                    .button(zoom_label)
                    .on_hover_text("Sesuaikan lebar panel")
                    .clicked()
                {
                    self.zoom_fit();
                }
                if ui.button("+").on_hover_text("Perbesar").clicked() {
                    self.zoom_in();
                }
            }
        });

        ui.add_space(4.0_f32);

        if let Some(err) = &self.last_error {
            Frame::new()
                .fill(palette.red_bg)
                .stroke(Stroke::new(1.0_f32, palette.red_border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(RichText::new(err).color(palette.red_text).strong());
                });
            ui.add_space(4.0_f32);
        }

        match self.active_tab {
            ViewerTab::RenderedPdf if is_pdf => {
                self.ensure_page_rendered(ui.ctx(), path);
                Frame::new()
                    .fill(palette.header_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        egui::ScrollArea::both()
                            .id_salt("pdf_canvas_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(cached) = &self.cached {
                                    let raw_size = cached.texture.size_vec2();
                                    let display_size = if self.fit_width && raw_size.x > 0.0_f32 {
                                        let target_w = (ui.available_width() - 16.0_f32).max(260.0_f32);
                                        let ratio = target_w / raw_size.x;
                                        egui::vec2(target_w, raw_size.y * ratio)
                                    } else {
                                        raw_size
                                    };
                                    Frame::new()
                                        .fill(egui::Color32::WHITE)
                                        .stroke(Stroke::new(1.0_f32, palette.border))
                                        .show(ui, |ui| {
                                            ui.image((cached.texture.id(), display_size));
                                        });
                                } else {
                                    ui.label(
                                        RichText::new("Memuat halaman PDF...")
                                            .color(palette.text_secondary),
                                    );
                                }
                            });
                    });
            }
            _ => {
                Frame::new()
                    .fill(palette.panel_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("pdf_text_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if raw_text.trim().is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "Tidak ada teks yang dapat diekstrak dari file ini (kemungkinan PDF hasil scan/foto).",
                                        )
                                        .color(palette.red_text)
                                        .strong(),
                                    );
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(raw_text)
                                                .monospace()
                                                .color(palette.text_primary),
                                        )
                                        .wrap()
                                        .selectable(true),
                                    );
                                }
                            });
                    });
            }
        }
    }
}
