use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};
use surat_core::jenis::JENIS_VOCABULARY;
use surat_core::model::LinkConfidence;

use crate::state::{ExcelMode, FieldValidation, RowOrigin, TableRowState, WorkspaceState};
use crate::theme::Palette;
use crate::ui::{primary_button, status_chip, validation_colors, validation_tone, Tone};

/// Step 2 left pane: Excel source selector, scrollable 8-column row table, selected-row
/// validation/edit panel, and Catat ke Excel / Export Word actions.
pub fn show_step2_left_pane(
    ui: &mut egui::Ui,
    ws: &mut WorkspaceState,
    palette: &Palette,
) {
    // 1. Excel source bar (Existing vs New File)
    Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Target Excel:").strong());
                let prev_mode = ws.excel_mode;
                ui.selectable_value(&mut ws.excel_mode, ExcelMode::Existing, "File Existing");
                ui.selectable_value(&mut ws.excel_mode, ExcelMode::NewFile, "File Excel Baru");
                if ws.excel_mode != prev_mode {
                    ws.rebuild_table_rows();
                }

                ui.separator();

                match ws.excel_mode {
                    ExcelMode::Existing => {
                        if ui.button("Pilih File Excel").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Pilih file register Excel (.xlsx / .xls)")
                                .add_filter("Excel", &["xlsx", "xls"])
                                .pick_file()
                            {
                                ws.load_existing_excel(&path);
                            }
                        }

                        if !ws.available_sheets.is_empty() {
                            let mut next_sheet = ws.selected_sheet.clone();
                            egui::ComboBox::from_id_salt("excel_sheet_combo")
                                .selected_text(&ws.selected_sheet)
                                .show_ui(ui, |ui| {
                                    for name in &ws.available_sheets {
                                        ui.selectable_value(&mut next_sheet, name.clone(), name);
                                    }
                                });
                            if next_sheet != ws.selected_sheet {
                                ws.select_sheet(&next_sheet);
                            }
                        }

                        if let Some(p) = &ws.excel_path {
                            let name = p
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            ui.label(RichText::new(name).small().color(palette.text_secondary));
                        }
                    }
                    ExcelMode::NewFile => {
                        if ui.button("Pilih Lokasi Simpan (.xlsx)").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Simpan register Excel baru")
                                .set_file_name("Register-Surat-2026.xlsx")
                                .add_filter("Excel Workbook", &["xlsx"])
                                .save_file()
                            {
                                ws.set_new_excel_target(path);
                            }
                        }
                        ui.label("Sheet:");
                        ui.add(
                            egui::TextEdit::singleline(&mut ws.new_excel_sheet)
                                .desired_width(120.0_f32),
                        );
                        if let Some(p) = &ws.new_excel_path {
                            let name = p
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            ui.label(RichText::new(name).small().color(palette.text_secondary));
                        }
                    }
                }
            });
        });

    ui.add_space(6.0_f32);

    // 2. Action bar (select all/clear, Catat ke Excel, Export Word)
    let can_record = ws.can_record_excel();
    let can_export = ws.can_export_word();
    let checked_count = ws.checked_rows().len();

    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, palette, "Catat ke Excel", can_record)
            .on_disabled_hover_text(
                "Aktif jika ada baris [Baru] yang dicentang, target Excel dipilih, dan semua field validasi OK",
            )
            .clicked()
        {
            if let Err(err) = ws.record_checked_rows_to_excel() {
                ws.error_message = Some(err);
            }
        }

        if primary_button(
            ui,
            palette,
            &format!("Export Word ({checked_count})"),
            can_export,
        )
        .on_disabled_hover_text(
            "Aktif jika minimal 1 baris dicentang dan tidak ada field kuning, merah, atau tanggal ambigu yang belum dikonfirmasi",
        )
        .clicked()
        {
            if let Some(out_path) = rfd::FileDialog::new()
                .set_title("Simpan tabel rekap Word (.docx)")
                .set_file_name("rekap-surat-masuk.docx")
                .add_filter("Word Document", &["docx"])
                .save_file()
            {
                if let Err(err) = ws.export_checked_rows_to_word(&out_path) {
                    ws.error_message = Some(err);
                }
            }
        }

        ui.separator();
        if ui.small_button("Centang Tervalidasi").clicked() {
            for r in &mut ws.table_rows {
                if r.can_export_to_word() {
                    r.selected_for_export = true;
                }
            }
        }
        if ui.small_button("Bersihkan Centang").clicked() {
            for r in &mut ws.table_rows {
                r.selected_for_export = false;
            }
        }
    });

    ui.add_space(6.0_f32);

    // 3. Scrollable row table (all 8 Word columns + validation state)
    let table_height = (ui.available_height() - 275.0_f32).max(150.0_f32);
    if ws.table_rows.is_empty() {
        Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.label(RichText::new("Belum ada baris data").strong());
                ui.add_space(4.0_f32);
                ui.label(
                    RichText::new(
                        "Pilih file Excel existing di atas atau upload surat di Step 1 agar baris muncul di tabel ini.",
                    )
                    .color(palette.text_secondary),
                );
            });
    } else {
        let mut row_clicked: Option<usize> = None;

        Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                // Single horizontal scroll area capped to `table_height` wrapping a pinned header strip
                // + vertical scroll body, with strict fixed column widths so headers align to the pixel.
                let col_widths: [f32; 10] = [
                    30.0,  // Pilih
                    118.0, // Status
                    28.0,  // No
                    112.0, // Instansi
                    128.0, // No Surat
                    96.0,  // Jenis / Hal
                    108.0, // Tgl Masuk
                    92.0,  // Tgl Kegiatan
                    185.0, // Acara / Kegiatan
                    110.0, // Kepada
                ];
                let headers = [
                    "Pilih",
                    "Status",
                    "No",
                    "Instansi",
                    "No Surat",
                    "Jenis / Hal",
                    "Tgl Masuk",
                    "Tgl Kegiatan",
                    "Acara / Kegiatan",
                    "Kepada",
                ];

                egui::ScrollArea::horizontal()
                    .id_salt("step2_excel_table_h")
                    .max_height(table_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        // Pinned header row
                        Frame::new()
                            .fill(palette.header_bg)
                            .inner_margin(Margin::symmetric(4, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0_f32;
                                    for (title, &w) in headers.iter().zip(col_widths.iter()) {
                                        fixed_col(ui, w, |ui| {
                                            ui.label(
                                                RichText::new(*title)
                                                    .small()
                                                    .strong()
                                                    .color(palette.text_primary),
                                            );
                                        });
                                    }
                                });
                            });

                        egui::ScrollArea::vertical()
                            .id_salt("step2_excel_table_v")
                            .max_height((table_height - 30.0_f32).max(120.0_f32))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (idx, row) in ws.table_rows.iter_mut().enumerate() {
                                    let is_selected = ws.selected_row_idx == Some(idx);
                                    let row_bg = if is_selected {
                                        palette.row_selected_bg
                                    } else if idx % 2 == 1 {
                                        palette.row_alt_bg
                                    } else {
                                        palette.panel_bg
                                    };

                                    Frame::new()
                                        .fill(row_bg)
                                        .inner_margin(Margin::symmetric(4, 3))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0_f32;

                                                // 0: Checkbox
                                                fixed_col(ui, col_widths[0], |ui| {
                                                    let cb_resp = ui.checkbox(
                                                        &mut row.selected_for_export,
                                                        "",
                                                    );
                                                    if is_selected && ws.scroll_to_selected_row {
                                                        cb_resp.scroll_to_me(Some(
                                                            egui::Align::Center,
                                                        ));
                                                    }
                                                });

                                                // 1: Status
                                                fixed_col(ui, col_widths[1], |ui| {
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.spacing_mut().item_spacing =
                                                            egui::vec2(3.0_f32, 2.0_f32);
                                                        if matches!(
                                                            row.origin,
                                                            RowOrigin::NewFromLetter { .. }
                                                        ) {
                                                            if row.recorded_to_excel {
                                                                status_chip(
                                                                    ui,
                                                                    palette,
                                                                    Tone::Ok,
                                                                    "Tercatat",
                                                                );
                                                            } else {
                                                                status_chip(
                                                                    ui,
                                                                    palette,
                                                                    Tone::Neutral,
                                                                    "Baru",
                                                                );
                                                            }
                                                        } else if row.is_duplicate {
                                                            let label = match row.link_confidence {
                                                                Some(LinkConfidence::Fuzzy) => {
                                                                    "Fuzzy"
                                                                }
                                                                Some(LinkConfidence::Manual) => {
                                                                    "Manual"
                                                                }
                                                                _ => "Duplikat",
                                                            };
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Neutral,
                                                                label,
                                                            );
                                                        }

                                                        if row.has_red() {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Red,
                                                                "Koreksi",
                                                            );
                                                        } else if row.has_yellow() {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Yellow,
                                                                "Belum",
                                                            );
                                                        } else if row.has_unconfirmed_date() {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Yellow,
                                                                "Ambigu",
                                                            );
                                                        } else if row.has_invalid_or_empty_date() {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Red,
                                                                "Tgl?",
                                                            );
                                                        } else if row.has_unknown_jenis() {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Red,
                                                                "Jenis?",
                                                            );
                                                        } else if row.has_missing_required_text() {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Red,
                                                                "Kosong",
                                                            );
                                                        } else {
                                                            status_chip(
                                                                ui,
                                                                palette,
                                                                Tone::Ok,
                                                                "OK",
                                                            );
                                                        }
                                                    });
                                                });

                                                // 2: No
                                                let no_str = row
                                                    .no
                                                    .map(|n| n.to_string())
                                                    .unwrap_or_else(|| "-".to_string());
                                                fixed_col(ui, col_widths[2], |ui| {
                                                    if ui
                                                        .selectable_label(
                                                            is_selected,
                                                            RichText::new(&no_str).monospace(),
                                                        )
                                                        .clicked()
                                                    {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 3: Instansi / Pengirim
                                                fixed_col(ui, col_widths[3], |ui| {
                                                    if validated_cell(
                                                        ui,
                                                        palette,
                                                        &row.pengirim,
                                                        row.val_pengirim,
                                                        is_selected,
                                                        col_widths[3],
                                                    ) {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 4: No Surat
                                                let no_surat_disp = if row.no_surat.is_empty() {
                                                    "-"
                                                } else {
                                                    row.no_surat.as_str()
                                                };
                                                fixed_col(ui, col_widths[4], |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(no_surat_disp)
                                                                    .monospace()
                                                                    .small(),
                                                            )
                                                            .wrap()
                                                            .sense(egui::Sense::click()),
                                                        )
                                                        .clicked()
                                                    {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 5: Jenis Surat / Hal
                                                let jenis_disp = if row.jenis.is_empty() {
                                                    "(tidak dikenali)"
                                                } else {
                                                    row.jenis.as_str()
                                                };
                                                fixed_col(ui, col_widths[5], |ui| {
                                                    if validated_cell(
                                                        ui,
                                                        palette,
                                                        jenis_disp,
                                                        row.val_jenis,
                                                        is_selected,
                                                        col_widths[5],
                                                    ) {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 6: Tanggal Masuk
                                                fixed_col(ui, col_widths[6], |ui| {
                                                    let date_clicked = if row.has_unconfirmed_date()
                                                    {
                                                        let mut clicked = false;
                                                        Frame::new()
                                                            .fill(palette.yellow_bg)
                                                            .stroke(Stroke::new(
                                                                1.0_f32,
                                                                palette.yellow_border,
                                                            ))
                                                            .corner_radius(CornerRadius::same(3))
                                                            .inner_margin(Margin::symmetric(4, 2))
                                                            .show(ui, |ui| {
                                                                let resp = ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(format!(
                                                                            "{} [Ambigu]",
                                                                            row.tanggal_masuk
                                                                        ))
                                                                        .monospace()
                                                                        .small()
                                                                        .color(palette.yellow_text),
                                                                    )
                                                                    .wrap()
                                                                    .sense(egui::Sense::click()),
                                                                );
                                                                clicked = resp.clicked();
                                                            });
                                                        clicked
                                                    } else if row.has_invalid_or_empty_date() {
                                                        let mut clicked = false;
                                                        Frame::new()
                                                            .fill(palette.red_bg)
                                                            .stroke(Stroke::new(
                                                                1.0_f32,
                                                                palette.red_border,
                                                            ))
                                                            .corner_radius(CornerRadius::same(3))
                                                            .inner_margin(Margin::symmetric(4, 2))
                                                            .show(ui, |ui| {
                                                                let resp = ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new("Tgl wajib")
                                                                            .small()
                                                                            .color(
                                                                                palette.red_text,
                                                                            ),
                                                                    )
                                                                    .sense(egui::Sense::click()),
                                                                );
                                                                clicked = resp.clicked();
                                                            });
                                                        clicked
                                                    } else {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&row.tanggal_masuk)
                                                                    .monospace()
                                                                    .small(),
                                                            )
                                                            .sense(egui::Sense::click()),
                                                        )
                                                        .clicked()
                                                    };
                                                    if date_clicked {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 7: Tanggal Kegiatan
                                                let tgl_keg_disp = if row.tanggal_kegiatan.is_empty()
                                                {
                                                    "-"
                                                } else {
                                                    row.tanggal_kegiatan.as_str()
                                                };
                                                fixed_col(ui, col_widths[7], |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(tgl_keg_disp).small(),
                                                            )
                                                            .wrap()
                                                            .sense(egui::Sense::click()),
                                                        )
                                                        .clicked()
                                                    {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 8: Acara / Nama Kegiatan
                                                let acara_disp = if !row.acara.trim().is_empty() {
                                                    row.acara.as_str()
                                                } else if !row.nama_kegiatan.trim().is_empty() {
                                                    row.nama_kegiatan.as_str()
                                                } else if !row.raw_summary.trim().is_empty() {
                                                    row.raw_summary.as_str()
                                                } else {
                                                    ""
                                                };
                                                fixed_col(ui, col_widths[8], |ui| {
                                                    if validated_cell(
                                                        ui,
                                                        palette,
                                                        acara_disp,
                                                        row.val_kegiatan,
                                                        is_selected,
                                                        col_widths[8],
                                                    ) {
                                                        row_clicked = Some(idx);
                                                    }
                                                });

                                                // 9: Kepada
                                                let kepada_disp = if row.kepada.is_empty() {
                                                    "-"
                                                } else {
                                                    row.kepada.as_str()
                                                };
                                                fixed_col(ui, col_widths[9], |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(kepada_disp).small(),
                                                            )
                                                            .wrap()
                                                            .sense(egui::Sense::click()),
                                                        )
                                                        .clicked()
                                                    {
                                                        row_clicked = Some(idx);
                                                    }
                                                });
                                            });
                                        });
                                }
                            });
                    });
            });

        ws.scroll_to_selected_row = false;
        if let Some(idx) = row_clicked {
            ws.select_row(idx);
        }
    }

    ui.add_space(6.0_f32);

    // 4. Selected row validation & edit panel
    if let Some(sel_idx) = ws.selected_row_idx {
        if let Some(row) = ws.table_rows.get_mut(sel_idx) {
            show_row_editor(ui, row, palette);
        }
    }
}

fn fixed_col(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 20.0_f32),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            add(ui);
        },
    );
}

fn validated_cell(
    ui: &mut egui::Ui,
    palette: &Palette,
    text: &str,
    validation: FieldValidation,
    is_selected: bool,
    max_width: f32,
) -> bool {
    let (bg, border, fg) = validation_colors(palette, validation);
    let mut clicked = false;
    let frame_bg = match validation {
        FieldValidation::Confirmed if is_selected => palette.row_selected_bg,
        FieldValidation::Confirmed => palette.panel_bg,
        _ => bg,
    };
    let frame_stroke = match validation {
        FieldValidation::Confirmed if is_selected => Stroke::new(1.5_f32, palette.focus_ring),
        FieldValidation::Confirmed => Stroke::NONE,
        _ => Stroke::new(1.0_f32, border),
    };
    let text_color = match validation {
        FieldValidation::Confirmed => palette.text_primary,
        _ => fg,
    };

    Frame::new()
        .fill(frame_bg)
        .stroke(frame_stroke)
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(5, 2))
        .show(ui, |ui| {
            let inner_w = (max_width - 12.0_f32).max(40.0_f32);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            let label_text = if text.trim().is_empty() { "(kosong)" } else { text };
            let resp = ui.add(
                egui::Label::new(RichText::new(label_text).small().color(text_color))
                    .wrap()
                    .sense(egui::Sense::click()),
            );
            clicked = resp.clicked();
        });
    clicked
}

fn show_row_editor(ui: &mut egui::Ui, row: &mut TableRowState, palette: &Palette) {
    Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Validasi & Koreksi Baris Terpilih").strong());
                ui.separator();
                if ui.button("Konfirmasi 3 Field (OK)").clicked() {
                    row.confirm_all_three();
                }
                if row.has_unconfirmed_date() && ui.button("Konfirmasi Tanggal Masuk").clicked() {
                    row.date_confirmed = true;
                }
            });

            if row.has_unconfirmed_date() {
                ui.add_space(4.0_f32);
                status_chip(
                    ui,
                    palette,
                    Tone::Yellow,
                    "Tanggal Excel ini tersimpan sebagai tanggal numerik (hari <= 12). Periksa apakah DD/MM sudah benar lalu tekan Konfirmasi Tanggal Masuk.",
                );
            }

            ui.add_space(6.0_f32);

            egui::ScrollArea::vertical()
                .id_salt("step2_row_editor_scroll")
                .max_height(225.0_f32)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new("step2_row_editor_grid")
                        .num_columns(4)
                        .spacing([8.0_f32, 5.0_f32])
                        .show(ui, |ui| {
                            // 1. Jenis Surat (validated field)
                            ui.label("Jenis Surat");
                            let jenis_text = if row.jenis.trim().is_empty() {
                                "Tidak dikenali (pilih manual)".to_string()
                            } else {
                                row.jenis.clone()
                            };
                            egui::ComboBox::from_id_salt("step2_jenis_combo")
                                .selected_text(jenis_text)
                                .width(200.0_f32)
                                .show_ui(ui, |ui| {
                                    for &entry in JENIS_VOCABULARY {
                                        let is_sel = row.jenis == entry;
                                        if ui.selectable_label(is_sel, entry).clicked() {
                                            row.jenis = entry.to_string();
                                            row.jenis_is_known = true;
                                        }
                                    }
                                });
                            status_chip(
                                ui,
                                palette,
                                validation_tone(row.val_jenis),
                                row.val_jenis.tag(),
                            );
                            validation_buttons(ui, &mut row.val_jenis);
                            ui.end_row();

                            // 2. Nama Kegiatan (validated field)
                            ui.label("Nama Kegiatan");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.nama_kegiatan)
                                    .desired_width(200.0_f32),
                            );
                            status_chip(
                                ui,
                                palette,
                                validation_tone(row.val_kegiatan),
                                row.val_kegiatan.tag(),
                            );
                            validation_buttons(ui, &mut row.val_kegiatan);
                            ui.end_row();

                            // 3. Pengirim / Instansi (validated field)
                            ui.label("Pengirim / Instansi");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.pengirim)
                                    .desired_width(200.0_f32),
                            );
                            status_chip(
                                ui,
                                palette,
                                validation_tone(row.val_pengirim),
                                row.val_pengirim.tag(),
                            );
                            validation_buttons(ui, &mut row.val_pengirim);
                            ui.end_row();

                            // 4. Tanggal Masuk + No Surat
                            ui.label("Tanggal Masuk");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.tanggal_masuk)
                                    .desired_width(200.0_f32)
                                    .font(egui::TextStyle::Monospace),
                            );
                            ui.label("No Surat");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.no_surat)
                                    .desired_width(200.0_f32)
                                    .font(egui::TextStyle::Monospace),
                            );
                            ui.end_row();

                            // 5. Tanggal Kegiatan + Kepada
                            ui.label("Tanggal Kegiatan");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.tanggal_kegiatan)
                                    .desired_width(200.0_f32),
                            );
                            ui.label("Kepada (Yth.)");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.kepada)
                                    .desired_width(200.0_f32),
                            );
                            ui.end_row();

                            // 6. Acara (full text, wrapped multiline)
                            ui.label("Acara (Word)");
                            ui.add(
                                egui::TextEdit::multiline(&mut row.acara)
                                    .desired_width(200.0_f32)
                                    .desired_rows(2),
                            );
                            ui.label("File Surat");
                            ui.add(
                                egui::TextEdit::singleline(&mut row.file_surat)
                                    .desired_width(200.0_f32),
                            );
                            ui.end_row();
                        });
                });
        });
}

fn validation_buttons(ui: &mut egui::Ui, field: &mut FieldValidation) {
    ui.horizontal(|ui| {
        if ui
            .selectable_label(*field == FieldValidation::Confirmed, "Cocok")
            .clicked()
        {
            *field = FieldValidation::Confirmed;
        }
        if ui
            .selectable_label(*field == FieldValidation::Mismatch, "Tidak cocok")
            .clicked()
        {
            *field = FieldValidation::Mismatch;
        }
    });
}
