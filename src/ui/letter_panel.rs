use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};
use surat_core::jenis::JENIS_VOCABULARY;
use surat_core::linking::{format_as_ddmmyyyy, parse_date_str};
use surat_core::model::Jenis;

use crate::state::{AppStep, WorkspaceState};
use crate::theme::Palette;
use crate::ui::pdf_viewer::PdfViewerState;
use crate::ui::{primary_button, status_chip, validation_colors, Tone};

/// Step 1 screen: batch upload PDF/DOCX letters, review extracted fields, edit before Step 2.
pub fn show_step1(
    ui: &mut egui::Ui,
    ws: &mut WorkspaceState,
    viewer: &mut PdfViewerState,
    palette: &Palette,
) {
    // Action strip
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, palette, "Upload Surat (PDF / DOCX)", true).clicked() {
            if let Some(files) = rfd::FileDialog::new()
                .set_title("Pilih surat PDF atau DOCX (bisa lebih dari satu)")
                .add_filter("Surat (PDF, DOCX)", &["pdf", "docx"])
                .pick_files()
            {
                ws.upload_letters(&files);
            }
        }

        let can_continue = !ws.letters.is_empty();
        if ui
            .add_enabled(
                can_continue,
                egui::Button::new("Lanjut ke Step 2: Excel & Validasi"),
            )
            .clicked()
        {
            if ws.letters_dirty || ws.table_rows.is_empty() {
                ws.rebuild_table_rows();
            }
            ws.step = AppStep::Step2ExcelValidation;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} surat dimuat", ws.letters.len()))
                    .color(palette.text_secondary),
            );
        });
    });

    ui.add_space(8.0_f32);

    if ws.letters.is_empty() {
        Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(24))
            .show(ui, |ui| {
                ui.heading("Belum ada surat yang di-upload");
                ui.add_space(6.0_f32);
                ui.label(
                    RichText::new(
                        "Klik \"Upload Surat (PDF / DOCX)\" untuk memuat satu atau banyak surat sekaligus. Setiap surat akan diekstrak Nomor, Hal, Jenis Surat, Tanggal Kegiatan, Acara, dan Yth/Kepada secara lokal tanpa koneksi internet.",
                    )
                    .color(palette.text_secondary),
                );
                ui.add_space(12.0_f32);
                if ui
                    .button("Atau langsung buka Excel existing di Step 2")
                    .clicked()
                {
                    ws.step = AppStep::Step2ExcelValidation;
                }
            });
        return;
    }

    let available_w = ui.available_width();
    let left_w = (available_w * 0.48_f32).clamp(360.0_f32, 620.0_f32);

    ui.horizontal_top(|ui| {
        // Left column: uploaded letter list + field editor
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.label(RichText::new("Daftar Surat").strong());
                ui.add_space(4.0_f32);

                let mut to_select: Option<usize> = None;
                let mut to_remove: Option<usize> = None;

                Frame::new()
                    .fill(palette.panel_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("step1_letter_list")
                            .max_height(140.0_f32)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for (idx, item) in ws.letters.iter().enumerate() {
                                    let selected = ws.selected_letter_idx == Some(idx);
                                    let row_bg = if selected {
                                        palette.row_selected_bg
                                    } else {
                                        palette.panel_bg
                                    };
                                    Frame::new()
                                        .fill(row_bg)
                                        .corner_radius(CornerRadius::same(3))
                                        .inner_margin(Margin::symmetric(6, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let resp = ui.selectable_label(
                                                    selected,
                                                    RichText::new(&item.filename).strong(),
                                                );
                                                if resp.clicked() {
                                                    to_select = Some(idx);
                                                }

                                                if item.text_empty_warning {
                                                    status_chip(ui, palette, Tone::Red, "Scan / kosong");
                                                } else if !item.letter.jenis.is_known() {
                                                    status_chip(
                                                        ui,
                                                        palette,
                                                        Tone::Yellow,
                                                        "Jenis tidak dikenali",
                                                    );
                                                } else {
                                                    status_chip(ui, palette, Tone::Ok, "OK");
                                                }

                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui.small_button("Hapus").clicked() {
                                                            to_remove = Some(idx);
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                }
                            });
                    });

                if let Some(idx) = to_select {
                    ws.selected_letter_idx = Some(idx);
                }
                if let Some(idx) = to_remove {
                    ws.remove_letter(idx);
                    return;
                }

                ui.add_space(10.0_f32);

                if let Some(idx) = ws.selected_letter_idx {
                    if let Some(item) = ws.letters.get_mut(idx) {
                        let edited = show_step1_editor(ui, item, palette);
                        if edited {
                            ws.letters_dirty = true;
                        }
                    }
                }
            },
        );

        ui.separator();

        // Right column: live PDF / text viewer for the selected letter
        ui.vertical(|ui| {
            let doc = ws.selected_letter_idx.and_then(|i| ws.letters.get(i)).map(|u| {
                (
                    u.path.as_path(),
                    u.filename.as_str(),
                    u.is_pdf,
                    u.raw_text.as_str(),
                )
            });
            viewer.show(ui, palette, doc);
        });
    });
}

fn show_step1_editor(
    ui: &mut egui::Ui,
    item: &mut crate::state::UploadedLetter,
    palette: &Palette,
) -> bool {
    let mut changed = false;
    ui.label(RichText::new("Hasil Ekstraksi (periksa & koreksi)").strong());
    ui.add_space(4.0_f32);

    if item.text_empty_warning {
        Frame::new()
            .fill(palette.red_bg)
            .stroke(Stroke::new(1.0_f32, palette.red_border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Peringatan: PDF ini tidak memiliki text layer (kemungkinan hasil scan). Isi field secara manual dengan membaca halaman PDF di sebelah kanan.",
                    )
                    .color(palette.red_text)
                    .strong(),
                );
            });
        ui.add_space(6.0_f32);
    }

    Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("step1_field_editor")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("step1_fields_grid")
                        .num_columns(3)
                        .spacing([8.0_f32, 6.0_f32])
                        .show(ui, |ui| {
                            // Nomor Surat
                            ui.label("Nomor Surat");
                            let mut nomor = item.letter.nomor.clone().unwrap_or_default();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut nomor)
                                        .desired_width(240.0_f32)
                                        .font(egui::TextStyle::Monospace),
                                )
                                .changed()
                            {
                                item.letter.nomor = non_empty_opt(&nomor);
                                changed = true;
                            }
                            field_presence_chip(ui, palette, !nomor.trim().is_empty());
                            ui.end_row();

                            // Hal (original line)
                            ui.label("Hal (Nama Kegiatan)");
                            let mut hal = item.letter.hal.clone().unwrap_or_default();
                            if ui
                                .add(egui::TextEdit::singleline(&mut hal).desired_width(240.0_f32))
                                .changed()
                            {
                                item.letter.hal = non_empty_opt(&hal);
                                changed = true;
                            }
                            field_presence_chip(ui, palette, !hal.trim().is_empty());
                            ui.end_row();

                            // Jenis Surat dropdown
                            ui.label("Jenis Surat");
                            let selected_label = match &item.letter.jenis {
                                Jenis::Known(k) => k.clone(),
                                Jenis::Unknown(_) => "Tidak dikenali (pilih manual)".to_string(),
                            };
                            egui::ComboBox::from_id_salt("step1_jenis_combo")
                                .selected_text(selected_label)
                                .width(240.0_f32)
                                .show_ui(ui, |ui| {
                                    for &entry in JENIS_VOCABULARY {
                                        let is_sel =
                                            matches!(&item.letter.jenis, Jenis::Known(k) if k == entry);
                                        if ui.selectable_label(is_sel, entry).clicked() {
                                            item.letter.jenis = Jenis::Known(entry.to_string());
                                            changed = true;
                                        }
                                    }
                                });
                            if item.letter.jenis.is_known() {
                                status_chip(ui, palette, Tone::Ok, "OK");
                            } else {
                                status_chip(ui, palette, Tone::Yellow, "Tidak dikenali");
                            }
                            ui.end_row();

                            // Pengirim (Instansi)
                            ui.label("Pengirim / Instansi");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut item.pengirim_draft)
                                        .hint_text("mis. Fakultas, HIMAFO, DMF IP UM")
                                        .desired_width(240.0_f32),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            field_presence_chip(ui, palette, !item.pengirim_draft.trim().is_empty());
                            ui.end_row();

                            // Tanggal Masuk (DD/MM/YYYY)
                            ui.label("Tanggal Masuk");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut item.tanggal_masuk_draft)
                                        .hint_text("DD/MM/YYYY")
                                        .desired_width(240.0_f32)
                                        .font(egui::TextStyle::Monospace),
                                )
                                .changed()
                            {
                                if let Some(formatted) = format_as_ddmmyyyy(&item.tanggal_masuk_draft)
                                {
                                    if parse_date_str(&item.tanggal_masuk_draft).is_some()
                                        && item.tanggal_masuk_draft.contains(' ')
                                    {
                                        item.tanggal_masuk_draft = formatted;
                                    }
                                }
                                changed = true;
                            }
                            field_presence_chip(
                                ui,
                                palette,
                                parse_date_str(&item.tanggal_masuk_draft).is_some(),
                            );
                            ui.end_row();

                            // Tanggal Kegiatan
                            ui.label("Tanggal Kegiatan");
                            let mut tgl_keg =
                                item.letter.tanggal_kegiatan.clone().unwrap_or_default();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut tgl_keg)
                                        .desired_width(240.0_f32),
                                )
                                .changed()
                            {
                                item.letter.tanggal_kegiatan = non_empty_opt(&tgl_keg);
                                changed = true;
                            }
                            field_presence_chip(ui, palette, !tgl_keg.trim().is_empty());
                            ui.end_row();

                            // Kepada (Yth.)
                            ui.label("Kepada (Yth.)");
                            let mut kepada = item.letter.kepada.clone().unwrap_or_default();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut kepada)
                                        .desired_width(240.0_f32),
                                )
                                .changed()
                            {
                                item.letter.kepada = non_empty_opt(&kepada);
                                changed = true;
                            }
                            field_presence_chip(ui, palette, !kepada.trim().is_empty());
                            ui.end_row();

                            // Acara (multiline wrapping)
                            ui.label("Acara");
                            let mut acara = item.letter.acara.clone().unwrap_or_default();
                            if ui
                                .add(
                                    egui::TextEdit::multiline(&mut acara)
                                        .desired_width(240.0_f32)
                                        .desired_rows(3),
                                )
                                .changed()
                            {
                                item.letter.acara = non_empty_opt(&acara);
                                changed = true;
                            }
                            field_presence_chip(ui, palette, !acara.trim().is_empty());
                            ui.end_row();
                        });
                });
        });

    changed
}

/// Right pane in Step 2: uploaded PDF list + mirrored validation highlights + live PDF viewer.
pub fn show_step2_right_pane(
    ui: &mut egui::Ui,
    ws: &mut WorkspaceState,
    viewer: &mut PdfViewerState,
    palette: &Palette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Panel Surat & Penampil PDF").strong());
        if ui.small_button("+ Upload Surat").clicked() {
            if let Some(files) = rfd::FileDialog::new()
                .set_title("Tambah surat PDF atau DOCX")
                .add_filter("Surat (PDF, DOCX)", &["pdf", "docx"])
                .pick_files()
            {
                ws.upload_letters(&files);
            }
        }
    });
    ui.add_space(4.0_f32);

    // Uploaded letters list (clicking a PDF highlights its paired Excel row; buttons allow manual link/unlink)
    if !ws.letters.is_empty() {
        let mut clicked_letter: Option<usize> = None;
        let mut link_letter_to_selected: Option<usize> = None;
        let mut trigger_unlink = false;

        let selected_is_existing = ws
            .selected_row_idx
            .and_then(|i| ws.table_rows.get(i))
            .map(|r| matches!(r.origin, crate::state::RowOrigin::ExistingExcel { .. }))
            .unwrap_or(false);
        let selected_linked_letter = ws
            .selected_row_idx
            .and_then(|i| ws.table_rows.get(i))
            .and_then(|r| r.linked_letter_index);

        Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("step2_pdf_list")
                    .max_height(96.0_f32)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (idx, item) in ws.letters.iter().enumerate() {
                            let selected = ws.selected_letter_idx == Some(idx);
                            let paired_row = ws
                                .table_rows
                                .iter()
                                .find(|r| r.linked_letter_index == Some(idx));
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .selectable_label(selected, RichText::new(&item.filename).strong())
                                    .clicked()
                                {
                                    clicked_letter = Some(idx);
                                }
                                if item.text_empty_warning {
                                    status_chip(ui, palette, Tone::Red, "Scan / kosong");
                                }
                                if let Some(row) = paired_row {
                                    if row.is_duplicate {
                                        status_chip(ui, palette, Tone::Neutral, "Taut Excel");
                                    } else {
                                        status_chip(ui, palette, Tone::Ok, "Baris Baru");
                                    }
                                }
                                if selected_is_existing {
                                    if selected_linked_letter == Some(idx) {
                                        if ui.small_button("Lepas tautan").clicked() {
                                            trigger_unlink = true;
                                        }
                                    } else if ui.small_button("Tautkan ke baris").clicked() {
                                        link_letter_to_selected = Some(idx);
                                    }
                                }
                            });
                        }
                    });
            });
        if let Some(idx) = clicked_letter {
            ws.select_letter(idx);
        }
        if let Some(idx) = link_letter_to_selected {
            ws.manual_link_letter_to_selected_row(idx);
        }
        if trigger_unlink {
            ws.unlink_selected_row();
        }
        ui.add_space(6.0_f32);
    }

    // Mirrored yellow/red/OK validation comparison box for the 3 mandatory fields
    // (Jenis Surat, Nama Kegiatan, Pengirim) on the right pane alongside the PDF!
    if let Some(row_idx) = ws.selected_row_idx {
        if let Some(row) = ws.table_rows.get(row_idx) {
            let paired_letter = row
                .linked_letter_index
                .and_then(|li| ws.letters.get(li));
            Frame::new()
                .fill(palette.panel_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Bandingkan 3 Field Validasi (PDF vs Excel)")
                            .small()
                            .strong()
                            .color(palette.text_secondary),
                    );
                    ui.add_space(4.0_f32);
                    ui.horizontal_wrapped(|ui| {
                        let pdf_jenis = paired_letter
                            .map(|u| match &u.letter.jenis {
                                Jenis::Known(k) => k.as_str(),
                                Jenis::Unknown(raw) if !raw.is_empty() => raw.as_str(),
                                _ => "(kosong)",
                            })
                            .unwrap_or("(tidak ada PDF)");
                        let pdf_hal = paired_letter
                            .and_then(|u| u.letter.hal.as_deref())
                            .unwrap_or("(tidak ada PDF)");
                        let pdf_pengirim = paired_letter
                            .map(|u| {
                                if u.pengirim_draft.trim().is_empty() {
                                    "(lihat kop PDF)"
                                } else {
                                    u.pengirim_draft.as_str()
                                }
                            })
                            .unwrap_or("(tidak ada PDF)");

                        mirrored_field_box(
                            ui,
                            palette,
                            "Jenis Surat",
                            pdf_jenis,
                            row.val_jenis,
                        );
                        mirrored_field_box(
                            ui,
                            palette,
                            "Nama Kegiatan",
                            pdf_hal,
                            row.val_kegiatan,
                        );
                        mirrored_field_box(
                            ui,
                            palette,
                            "Pengirim",
                            pdf_pengirim,
                            row.val_pengirim,
                        );
                    });
                });
            ui.add_space(6.0_f32);
        }
    }

    // Live PDF viewer
    let doc = ws.selected_letter_idx.and_then(|i| ws.letters.get(i)).map(|u| {
        (
            u.path.as_path(),
            u.filename.as_str(),
            u.is_pdf,
            u.raw_text.as_str(),
        )
    });
    viewer.show(ui, palette, doc);
}

fn mirrored_field_box(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    value: &str,
    validation: crate::state::FieldValidation,
) {
    let (bg, border, fg) = validation_colors(palette, validation);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!("{label} [{}]", validation.tag()))
                        .small()
                        .strong()
                        .color(fg),
                );
                ui.label(RichText::new(value).small().color(fg));
            });
        });
}

fn field_presence_chip(ui: &mut egui::Ui, palette: &Palette, ok: bool) {
    if ok {
        status_chip(ui, palette, Tone::Ok, "OK");
    } else {
        status_chip(ui, palette, Tone::Yellow, "Belum ditemukan");
    }
}

fn non_empty_opt(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}
