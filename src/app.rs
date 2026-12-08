use std::path::PathBuf;

use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};

use crate::state::{AppStep, WorkspaceState};
use crate::theme::{apply_theme, bold_text, display_text, ThemeMode};
use crate::ui::letter_panel::{show_step1, show_step2_right_pane};
use crate::ui::pdf_viewer::PdfViewerState;
use crate::ui::table::show_step2_left_pane;
use crate::ui::{nav_link_button, primary_button, secondary_button};

/// Optional automated visual-capture runner (invoked only via `--capture-ui <out_dir>`).
pub struct CaptureSession {
    out_dir: PathBuf,
    stage: usize,
    wait_frames: u8,
    pending_filename: Option<String>,
}

impl CaptureSession {
    pub fn new(out_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&out_dir);
        Self {
            out_dir,
            stage: 0,
            wait_frames: 10,
            pending_filename: None,
        }
    }
}

pub struct App {
    pub ws: WorkspaceState,
    pub viewer: PdfViewerState,
    pub theme_mode: ThemeMode,
    pub capture: Option<CaptureSession>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            ws: WorkspaceState::new(),
            viewer: PdfViewerState::default(),
            theme_mode: ThemeMode::Light,
            capture: None,
        }
    }
}

impl App {
    pub fn with_capture(out_dir: PathBuf, pdf_path: PathBuf, xlsx_path: PathBuf) -> Self {
        let mut app = Self::default();
        app.ws.upload_letters(&[pdf_path]);
        app.ws.load_existing_excel(&xlsx_path);
        app.ws.step = AppStep::Step1Letters;
        app.ws.selected_letter_idx = Some(0);
        app.capture = Some(CaptureSession::new(out_dir));
        app
    }

    fn drive_capture(&mut self, ctx: &egui::Context) {
        let Some(cap) = &mut self.capture else {
            return;
        };

        // Check if screenshot arrived in this frame's events
        let mut captured_image = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    captured_image = Some(image.clone());
                }
            }
        });

        if let (Some(img), Some(fname)) = (captured_image, cap.pending_filename.take()) {
            let out_path = cap.out_dir.join(fname);
            let _ = save_color_image_png(&img, &out_path);
            cap.stage += 1;
            cap.wait_frames = 12;
            ctx.request_repaint();
            return;
        }

        if cap.pending_filename.is_some() {
            ctx.request_repaint();
            return;
        }

        // Configure each UI state before capturing
        match cap.stage {
            0 => {
                // Stage 0: Step 1 (uploaded UM BBM letter + PDF preview, Light mode)
                self.theme_mode = ThemeMode::Light;
                self.ws.step = AppStep::Step1Letters;
                self.ws.selected_letter_idx = Some(0);
            }
            1 => {
                // Stage 1: Step 2 Split Validation Light mode (UM BBM row selected -> paired PDF open, yellow highlights)
                self.theme_mode = ThemeMode::Light;
                self.ws.step = AppStep::Step2ExcelValidation;
                if let Some(um_idx) = self
                    .ws
                    .table_rows
                    .iter()
                    .position(|r| r.file_surat == "2. Undangan UM BBM.pdf")
                {
                    self.ws.select_row(um_idx);
                    self.ws.table_rows[um_idx].selected_for_export = true;
                }
            }
            2 => {
                // Stage 2: Step 2 Split Validation Dark mode (UM BBM confirmed OK + Pelantikan ambiguous visible)
                self.theme_mode = ThemeMode::Dark;
                self.ws.step = AppStep::Step2ExcelValidation;
                if let Some(um_idx) = self
                    .ws
                    .table_rows
                    .iter()
                    .position(|r| r.file_surat == "2. Undangan UM BBM.pdf")
                {
                    self.ws.select_row(um_idx);
                    self.ws.table_rows[um_idx].confirm_all_three();
                    self.ws.table_rows[um_idx].selected_for_export = true;
                }
            }
            3 => {
                // Stage 3: Step 2 Light mode selecting unpaired HIMAFO row -> "PDF tidak ditemukan"
                self.theme_mode = ThemeMode::Light;
                self.ws.step = AppStep::Step2ExcelValidation;
                self.ws.select_row(0);
            }
            4 => {
                // Stage 4: Step 1 Empty State Light mode -> bold editorial cream/vermilion poster layout
                self.theme_mode = ThemeMode::Light;
                self.ws.letters.clear();
                self.ws.selected_letter_idx = None;
                self.ws.step = AppStep::Step1Letters;
            }
            _ => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        if cap.wait_frames > 0 {
            cap.wait_frames -= 1;
            ctx.request_repaint();
        } else {
            let fname = match cap.stage {
                0 => "01-step1-letters-light.png",
                1 => "02-step2-validation-light.png",
                2 => "03-step2-validated-dark.png",
                3 => "04-step2-pdf-missing-light.png",
                4 => "05-step1-empty-light.png",
                _ => return,
            };
            cap.pending_filename = Some(fname.to_string());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            ctx.request_repaint();
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                self.ws.status_message = None;
                self.ws.warning_message = None;
                self.ws.error_message = None;
            }
            if self.ws.step == AppStep::Step2ExcelValidation && !self.ws.table_rows.is_empty() {
                if i.key_pressed(egui::Key::ArrowDown) {
                    let next = self
                        .ws
                        .selected_row_idx
                        .map(|idx| (idx + 1).min(self.ws.table_rows.len() - 1))
                        .unwrap_or(0);
                    self.ws.select_row(next);
                } else if i.key_pressed(egui::Key::ArrowUp) {
                    let prev = self
                        .ws
                        .selected_row_idx
                        .map(|idx| idx.saturating_sub(1))
                        .unwrap_or(0);
                    self.ws.select_row(prev);
                }
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drive_capture(ctx);
        let palette = apply_theme(ctx, self.theme_mode);
        self.handle_keyboard(ctx);

        // Editorial top navigation bar directly on warm cream canvas (echoing screenshotDesign.png)
        let header_resp = egui::TopBottomPanel::top("top_header")
            .frame(
                Frame::new()
                    .fill(palette.canvas_bg)
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left: stacked/editorial condensed vermilion brand mark + author credit
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0_f32;
                        ui.label(display_text("SURAT ENTRIER", 26.0_f32, palette.brand_title));
                        ui.label(bold_text(
                            "made by virzarasydan",
                            10.5_f32,
                            palette.text_secondary,
                        ));
                    });

                    ui.add_space(28.0_f32);

                    // Center-left: flat uppercase editorial nav links
                    let step1_active = self.ws.step == AppStep::Step1Letters;
                    let step2_active = self.ws.step == AppStep::Step2ExcelValidation;

                    if nav_link_button(ui, &palette, "1. Upload & Periksa Surat", step1_active) {
                        self.ws.step = AppStep::Step1Letters;
                    }
                    ui.add_space(12.0_f32);
                    if nav_link_button(ui, &palette, "2. Validasi Excel & Export", step2_active) {
                        if self.ws.letters_dirty {
                            self.ws.rebuild_table_rows();
                        }
                        self.ws.step = AppStep::Step2ExcelValidation;
                    }

                    // Far right: signature vermilion rounded CTA + ink-outlined theme toggle
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, &palette, "+ Upload Surat", true).clicked() {
                            if let Some(files) = rfd::FileDialog::new()
                                .set_title("Pilih surat PDF atau DOCX (bisa lebih dari satu)")
                                .add_filter("Surat (PDF, DOCX)", &["pdf", "docx"])
                                .pick_files()
                            {
                                self.ws.upload_letters(&files);
                            }
                        }
                        ui.add_space(6.0_f32);
                        if secondary_button(ui, &palette, self.theme_mode.label(), true).clicked() {
                            self.theme_mode = self.theme_mode.toggle();
                        }
                    });
                });
            });
        // Subtle 1px warm hairline separating open cream top bar from workspace
        let hrect = header_resp.response.rect;
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("top_header_rule"),
        ))
        .line_segment(
            [
                egui::pos2(hrect.left(), hrect.bottom()),
                egui::pos2(hrect.right(), hrect.bottom()),
            ],
            Stroke::new(1.0_f32, palette.card_border),
        );

        // Status / warning / error feedback banners (R-27)
        if self.ws.error_message.is_some()
            || self.ws.warning_message.is_some()
            || self.ws.status_message.is_some()
        {
            egui::TopBottomPanel::bottom("feedback_bar")
                .frame(
                    Frame::new()
                        .fill(palette.canvas_bg)
                        .inner_margin(Margin::symmetric(12, 6)),
                )
                .show(ctx, |ui| {
                    if let Some(err) = self.ws.error_message.clone() {
                        Frame::new()
                            .fill(palette.red_bg)
                            .stroke(Stroke::new(1.0_f32, palette.red_border))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&err).color(palette.red_text).strong(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Tutup").clicked() {
                                                self.ws.error_message = None;
                                            }
                                        },
                                    );
                                });
                            });
                    }
                    if let Some(warn) = self.ws.warning_message.clone() {
                        Frame::new()
                            .fill(palette.yellow_bg)
                            .stroke(Stroke::new(1.0_f32, palette.yellow_border))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&warn).color(palette.yellow_text).strong(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Tutup").clicked() {
                                                self.ws.warning_message = None;
                                            }
                                        },
                                    );
                                });
                            });
                    }
                    if let Some(msg) = self.ws.status_message.clone() {
                        Frame::new()
                            .fill(palette.ok_bg)
                            .stroke(Stroke::new(1.0_f32, palette.ok_border))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&msg).color(palette.ok_text));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Tutup").clicked() {
                                                self.ws.status_message = None;
                                            }
                                        },
                                    );
                                });
                            });
                    }
                });
        }

        // Main workspace
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas_bg)
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| match self.ws.step {
                AppStep::Step1Letters => {
                    show_step1(ui, &mut self.ws, &mut self.viewer, &palette);
                }
                AppStep::Step2ExcelValidation => {
                    let total_w = ui.available_width();
                    let left_w = (total_w * 0.56_f32).clamp(440.0_f32, 920.0_f32);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                show_step2_left_pane(ui, &mut self.ws, &palette);
                            },
                        );
                        ui.add_space(12.0_f32);
                        ui.vertical(|ui| {
                            show_step2_right_pane(ui, &mut self.ws, &mut self.viewer, &palette);
                        });
                    });
                }
            });
    }
}

fn save_color_image_png(image: &egui::ColorImage, path: &PathBuf) -> std::io::Result<()> {
    let [w, h] = image.size;
    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in &image.pixels {
        rgb.push(px.r());
        rgb.push(px.g());
        rgb.push(px.b());
    }
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    ppm.extend_from_slice(&rgb);
    // Write raw PPM alongside PNG or convert via minimal PNG encoder
    let png_bytes = encode_rgb_png(w as u32, h as u32, &rgb);
    std::fs::write(path, png_bytes)
}

fn encode_rgb_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    // Uncompressed deflate blocks inside valid zlib stream: zero extra crate dependency.
    let stride = (width as usize) * 3;
    let mut raw = Vec::with_capacity((stride + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * stride..(y + 1) * stride]);
    }
    let zlib_data = zlib_store(&raw);

    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // RGB
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    write_png_chunk(&mut out, b"IHDR", &ihdr);
    write_png_chunk(&mut out, b"IDAT", &zlib_data);
    write_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(tag);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn zlib_store(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + (data.len() / 65535 + 1) * 5 + 6);
    out.push(0x78);
    out.push(0x01);
    let mut offset = 0usize;
    while offset < data.len() {
        let chunk_len = (data.len() - offset).min(65_535);
        let is_final = offset + chunk_len == data.len();
        out.push(if is_final { 0x01 } else { 0x00 });
        let len16 = chunk_len as u16;
        out.extend_from_slice(&len16.to_le_bytes());
        out.extend_from_slice(&(!len16).to_le_bytes());
        out.extend_from_slice(&data[offset..offset + chunk_len]);
        offset += chunk_len;
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
