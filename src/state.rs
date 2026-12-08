use std::collections::HashMap;
use std::path::{Path, PathBuf};

use surat_core::docx_read::{extract_docx_text, parse_docx_letter};
use surat_core::excel::{read_sheet, sheet_names};
use surat_core::excel_write::{append_row, create_new_register};
use surat_core::jenis::{classify_jenis, JENIS_VOCABULARY};
use surat_core::letter::{extract_pdf_text, parse_letter_text};
use surat_core::linking::{
    excel_month_label_from_date_str, format_as_ddmmyyyy, link_letters, month_banner_from_date_str,
};
use surat_core::model::{ExportRow, Jenis, Letter, LinkConfidence, NewRow, Row};
use surat_core::word::build_recap_docx;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppStep {
    #[default]
    Step1Letters,
    Step2ExcelValidation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExcelMode {
    #[default]
    Existing,
    NewFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldValidation {
    #[default]
    Pending,
    Confirmed,
    Mismatch,
}

impl FieldValidation {
    pub fn tag(self) -> &'static str {
        match self {
            FieldValidation::Pending => "Belum valid",
            FieldValidation::Confirmed => "OK",
            FieldValidation::Mismatch => "Perlu koreksi",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UploadedLetter {
    pub path: PathBuf,
    pub filename: String,
    pub is_pdf: bool,
    pub raw_text: String,
    pub text_empty_warning: bool,
    pub letter: Letter,
    pub pengirim_draft: String,
    pub tanggal_masuk_draft: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowOrigin {
    NewFromLetter { letter_index: usize },
    ExistingExcel { excel_index: usize },
}

#[derive(Debug, Clone)]
pub struct TableRowState {
    pub origin: RowOrigin,
    pub selected_for_export: bool,
    pub linked_letter_index: Option<usize>,
    pub link_confidence: Option<LinkConfidence>,
    pub is_duplicate: bool,
    pub recorded_to_excel: bool,

    pub bulan: String,
    pub tanggal_masuk: String,
    pub tanggal_ambiguous: bool,
    pub date_confirmed: bool,
    pub no: Option<u32>,
    pub jenis: String,
    pub jenis_is_known: bool,
    pub nama_kegiatan: String,
    pub pengirim: String,
    pub file_surat: String,
    pub no_surat: String,
    pub tanggal_kegiatan: String,
    pub acara: String,
    pub kepada: String,

    pub val_jenis: FieldValidation,
    pub val_kegiatan: FieldValidation,
    pub val_pengirim: FieldValidation,
}

impl TableRowState {
    pub fn has_yellow(&self) -> bool {
        self.val_jenis == FieldValidation::Pending
            || self.val_kegiatan == FieldValidation::Pending
            || self.val_pengirim == FieldValidation::Pending
    }

    pub fn has_red(&self) -> bool {
        self.val_jenis == FieldValidation::Mismatch
            || self.val_kegiatan == FieldValidation::Mismatch
            || self.val_pengirim == FieldValidation::Mismatch
    }

    pub fn is_validated(&self) -> bool {
        self.val_jenis == FieldValidation::Confirmed
            && self.val_kegiatan == FieldValidation::Confirmed
            && self.val_pengirim == FieldValidation::Confirmed
    }

    pub fn has_unconfirmed_date(&self) -> bool {
        self.tanggal_ambiguous && !self.date_confirmed
    }

    pub fn has_unknown_jenis(&self) -> bool {
        !self.jenis_is_known || self.jenis.trim().is_empty()
    }

    pub fn can_record_to_excel(&self) -> bool {
        matches!(self.origin, RowOrigin::NewFromLetter { .. })
            && !self.recorded_to_excel
            && self.is_validated()
            && !self.has_unconfirmed_date()
            && !self.has_unknown_jenis()
            && !self.tanggal_masuk.trim().is_empty()
    }

    pub fn can_export_to_word(&self) -> bool {
        self.is_validated() && !self.has_unconfirmed_date() && !self.has_unknown_jenis()
    }

    pub fn confirm_all_three(&mut self) {
        self.val_jenis = FieldValidation::Confirmed;
        self.val_kegiatan = FieldValidation::Confirmed;
        self.val_pengirim = FieldValidation::Confirmed;
    }

    pub fn to_export_row(&self) -> ExportRow {
        let bulan = month_banner_from_date_str(&self.tanggal_masuk)
            .unwrap_or_else(|| self.bulan.clone());
        let acara = if self.acara.trim().is_empty() {
            self.nama_kegiatan.clone()
        } else {
            self.acara.clone()
        };
        ExportRow {
            no: self.no,
            instansi: self.pengirim.clone(),
            no_surat: self.no_surat.clone(),
            hal: self.jenis.clone(),
            tanggal_masuk: self.tanggal_masuk.clone(),
            tanggal_kegiatan: self.tanggal_kegiatan.clone(),
            acara,
            kepada: self.kepada.clone(),
            bulan,
        }
    }

    pub fn to_new_excel_row(&self) -> NewRow {
        let bulan = if self.bulan.trim().is_empty() {
            excel_month_label_from_date_str(&self.tanggal_masuk)
                .unwrap_or_else(|| "MEI".to_string())
        } else {
            self.bulan.clone()
        };
        NewRow {
            bulan,
            tanggal_masuk_text: self.tanggal_masuk.clone(),
            jenis: self.jenis.clone(),
            nama_kegiatan: self.nama_kegiatan.clone(),
            pengirim: self.pengirim.clone(),
            file_surat: self.file_surat.clone(),
        }
    }
}

#[derive(Default)]
pub struct WorkspaceState {
    pub step: AppStep,
    pub excel_mode: ExcelMode,

    pub letters: Vec<UploadedLetter>,
    pub selected_letter_idx: Option<usize>,
    pub letters_dirty: bool,

    pub excel_path: Option<PathBuf>,
    pub available_sheets: Vec<String>,
    pub selected_sheet: String,
    pub excel_rows_raw: Vec<Row>,

    pub new_excel_path: Option<PathBuf>,
    pub new_excel_sheet: String,

    pub table_rows: Vec<TableRowState>,
    pub selected_row_idx: Option<usize>,
    pub scroll_to_selected_row: bool,

    pub status_message: Option<String>,
    pub error_message: Option<String>,
}

impl WorkspaceState {
    pub fn new() -> Self {
        Self {
            new_excel_sheet: "SURAT MASUK".to_string(),
            ..Default::default()
        }
    }

    pub fn upload_letters(&mut self, paths: &[PathBuf]) {
        self.error_message = None;
        let mut loaded = 0usize;
        let mut warnings = Vec::new();
        let mut errors = Vec::new();

        for path in paths {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let filename = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();

            let parsed = match ext.as_str() {
                "pdf" => match extract_pdf_text(path) {
                    Ok(raw_text) => {
                        let empty_warn = raw_text.trim().is_empty();
                        let mut letter = parse_letter_text(&raw_text);
                        letter.source_filename = Some(filename.clone());
                        Ok((true, raw_text, empty_warn, letter))
                    }
                    Err(e) => Err(format!("{filename}: {e}")),
                },
                "docx" => match (extract_docx_text(path), parse_docx_letter(path)) {
                    (Ok(raw_text), Ok(letter)) => {
                        let empty_warn = raw_text.trim().is_empty();
                        Ok((false, raw_text, empty_warn, letter))
                    }
                    (Err(e), _) | (_, Err(e)) => Err(format!("{filename}: {e}")),
                },
                _ => Err(format!("{filename}: format tidak didukung (harus .pdf atau .docx)")),
            };

            match parsed {
                Ok((is_pdf, raw_text, text_empty_warning, letter)) => {
                    if text_empty_warning {
                        warnings.push(format!(
                            "{filename}: tidak ada text layer (kemungkinan hasil scan); field dibiarkan kosong."
                        ));
                    }
                    let tanggal_masuk_draft = letter
                        .tanggal_surat
                        .as_deref()
                        .and_then(format_as_ddmmyyyy)
                        .unwrap_or_default();

                    self.letters.push(UploadedLetter {
                        path: path.clone(),
                        filename,
                        is_pdf,
                        raw_text,
                        text_empty_warning,
                        letter,
                        pengirim_draft: String::new(),
                        tanggal_masuk_draft,
                    });
                    loaded += 1;
                }
                Err(msg) => errors.push(msg),
            }
        }

        if self.selected_letter_idx.is_none() && !self.letters.is_empty() {
            self.selected_letter_idx = Some(0);
        }

        if loaded > 0 {
            self.rebuild_table_rows();
            self.letters_dirty = false;
            let mut status = format!("{loaded} surat berhasil dimuat.");
            if !warnings.is_empty() {
                status.push(' ');
                status.push_str(&warnings.join(" "));
            }
            self.status_message = Some(status);
        }
        if !errors.is_empty() {
            self.error_message = Some(errors.join("\n"));
        }
    }

    pub fn remove_letter(&mut self, index: usize) {
        if index < self.letters.len() {
            self.letters.remove(index);
            self.selected_letter_idx = if self.letters.is_empty() {
                None
            } else {
                Some(index.min(self.letters.len() - 1))
            };
            self.rebuild_table_rows();
            self.letters_dirty = false;
        }
    }

    pub fn load_existing_excel(&mut self, path: &Path) {
        self.error_message = None;
        match sheet_names(path) {
            Ok(names) => {
                if names.is_empty() {
                    self.error_message = Some("File Excel tidak memiliki sheet.".to_string());
                    return;
                }
                let default_sheet = names
                    .iter()
                    .find(|n| n.eq_ignore_ascii_case("SURAT MASUK"))
                    .cloned()
                    .unwrap_or_else(|| names[0].clone());
                self.excel_path = Some(path.to_path_buf());
                self.available_sheets = names;
                self.excel_mode = ExcelMode::Existing;
                self.select_sheet(&default_sheet);
            }
            Err(e) => {
                self.error_message = Some(format!("Gagal membuka Excel: {e}"));
            }
        }
    }

    pub fn select_sheet(&mut self, sheet_name: &str) {
        let Some(path) = self.excel_path.clone() else {
            return;
        };
        match read_sheet(&path, sheet_name) {
            Ok(sheet) => {
                self.selected_sheet = sheet.name;
                self.excel_rows_raw = sheet.rows;
                self.rebuild_table_rows();
                self.status_message = Some(format!(
                    "Sheet '{}' dimuat ({} baris).",
                    self.selected_sheet,
                    self.excel_rows_raw.len()
                ));
            }
            Err(e) => {
                self.error_message = Some(format!("Gagal membaca sheet '{sheet_name}': {e}"));
            }
        }
    }

    pub fn set_new_excel_target(&mut self, path: PathBuf) {
        self.excel_mode = ExcelMode::NewFile;
        self.new_excel_path = Some(path);
        if self.new_excel_sheet.trim().is_empty() {
            self.new_excel_sheet = "SURAT MASUK".to_string();
        }
        self.rebuild_table_rows();
    }

    /// Rebuilds the unified Step 2 row table:
    /// - New rows from unlinked letters appear at the top marked as `[Baru]`.
    /// - Existing Excel rows appear below; any letter matching an existing row is paired
    ///   (marked `[Duplikat]` so no double row is created) and populates NO SURAT,
    ///   TANGGAL KEGIATAN, ACARA, and KEPADA.
    pub fn rebuild_table_rows(&mut self) {
        let base_rows: &[Row] = match self.excel_mode {
            ExcelMode::Existing => &self.excel_rows_raw,
            ExcelMode::NewFile => &[],
        };
        let core_letters: Vec<Letter> = self.letters.iter().map(|u| u.letter.clone()).collect();
        let links = link_letters(base_rows, &core_letters);

        let mut row_to_link: HashMap<usize, (usize, LinkConfidence)> = HashMap::new();
        let mut linked_letters: HashMap<usize, usize> = HashMap::new();
        for link in &links {
            row_to_link.insert(link.row_index, (link.letter_index, link.confidence));
            linked_letters.insert(link.letter_index, link.row_index);
        }

        let mut rows = Vec::new();

        // 1. Unlinked uploaded letters become new rows at the top of the table.
        for (l_idx, uploaded) in self.letters.iter().enumerate() {
            if linked_letters.contains_key(&l_idx) {
                continue;
            }
            let (jenis_str, jenis_is_known) = match &uploaded.letter.jenis {
                Jenis::Known(k) => (k.clone(), true),
                Jenis::Unknown(_) => (String::new(), false),
            };
            let tanggal_masuk = uploaded.tanggal_masuk_draft.clone();
            let bulan = excel_month_label_from_date_str(&tanggal_masuk).unwrap_or_default();
            let nama_kegiatan = uploaded
                .letter
                .hal
                .clone()
                .or_else(|| uploaded.letter.acara.clone())
                .unwrap_or_default();
            let acara = uploaded
                .letter
                .acara
                .clone()
                .unwrap_or_else(|| nama_kegiatan.clone());

            rows.push(TableRowState {
                origin: RowOrigin::NewFromLetter {
                    letter_index: l_idx,
                },
                selected_for_export: true,
                linked_letter_index: Some(l_idx),
                link_confidence: Some(LinkConfidence::NewRow),
                is_duplicate: false,
                recorded_to_excel: false,
                bulan,
                tanggal_masuk,
                tanggal_ambiguous: false,
                date_confirmed: true,
                no: None,
                jenis: jenis_str,
                jenis_is_known,
                nama_kegiatan,
                pengirim: uploaded.pengirim_draft.clone(),
                file_surat: uploaded.filename.clone(),
                no_surat: uploaded.letter.nomor.clone().unwrap_or_default(),
                tanggal_kegiatan: uploaded.letter.tanggal_kegiatan.clone().unwrap_or_default(),
                acara,
                kepada: uploaded.letter.kepada.clone().unwrap_or_default(),
                val_jenis: FieldValidation::Pending,
                val_kegiatan: FieldValidation::Pending,
                val_pengirim: FieldValidation::Pending,
            });
        }

        // 2. Existing Excel rows below.
        for (r_idx, row) in base_rows.iter().enumerate() {
            let linked = row_to_link.get(&r_idx).copied();
            let linked_letter = linked.and_then(|(li, _)| self.letters.get(li));

            let jenis_known = !row.jenis.trim().is_empty()
                && (JENIS_VOCABULARY
                    .iter()
                    .any(|v| v.eq_ignore_ascii_case(row.jenis.trim()))
                    || matches!(
                        classify_jenis(&row.jenis, JENIS_VOCABULARY),
                        Jenis::Known(_)
                    ));

            let acara = linked_letter
                .and_then(|u| u.letter.acara.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| row.nama_kegiatan.clone());

            rows.push(TableRowState {
                origin: RowOrigin::ExistingExcel { excel_index: r_idx },
                selected_for_export: false,
                linked_letter_index: linked.map(|(li, _)| li),
                link_confidence: linked.map(|(_, c)| c),
                is_duplicate: linked.is_some(),
                recorded_to_excel: true,
                bulan: row
                    .month_label
                    .clone()
                    .or_else(|| excel_month_label_from_date_str(&row.tanggal_masuk_text))
                    .unwrap_or_default(),
                tanggal_masuk: row.tanggal_masuk_text.clone(),
                tanggal_ambiguous: row.tanggal_ambiguous,
                date_confirmed: !row.tanggal_ambiguous,
                no: row.no,
                jenis: row.jenis.clone(),
                jenis_is_known: jenis_known,
                nama_kegiatan: row.nama_kegiatan.clone(),
                pengirim: row.pengirim.clone(),
                file_surat: row.file_surat.clone(),
                no_surat: linked_letter
                    .and_then(|u| u.letter.nomor.clone())
                    .unwrap_or_default(),
                tanggal_kegiatan: linked_letter
                    .and_then(|u| u.letter.tanggal_kegiatan.clone())
                    .unwrap_or_default(),
                acara,
                kepada: linked_letter
                    .and_then(|u| u.letter.kepada.clone())
                    .unwrap_or_default(),
                val_jenis: FieldValidation::Pending,
                val_kegiatan: FieldValidation::Pending,
                val_pengirim: FieldValidation::Pending,
            });
        }

        self.table_rows = rows;
        self.letters_dirty = false;
        if let Some(sel) = self.selected_row_idx {
            if sel >= self.table_rows.len() {
                self.selected_row_idx = if self.table_rows.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
        } else if !self.table_rows.is_empty() {
            self.select_row(0);
        }
    }

    /// Selecting an Excel row automatically selects its paired uploaded PDF (or `None`
    /// so the right pane displays `"PDF tidak ditemukan"`, never opening the wrong file).
    pub fn select_row(&mut self, row_idx: usize) {
        if row_idx >= self.table_rows.len() {
            return;
        }
        self.selected_row_idx = Some(row_idx);
        self.scroll_to_selected_row = true;
        self.selected_letter_idx = self.table_rows[row_idx].linked_letter_index;
    }

    /// Selecting a PDF in the right pane highlights its paired Excel/table row on the left.
    pub fn select_letter(&mut self, letter_idx: usize) {
        if letter_idx >= self.letters.len() {
            return;
        }
        self.selected_letter_idx = Some(letter_idx);
        if let Some(row_idx) = self
            .table_rows
            .iter()
            .position(|r| r.linked_letter_index == Some(letter_idx))
        {
            self.selected_row_idx = Some(row_idx);
            self.scroll_to_selected_row = true;
        }
    }

    pub fn checked_rows(&self) -> Vec<&TableRowState> {
        self.table_rows
            .iter()
            .filter(|r| r.selected_for_export)
            .collect()
    }

    /// Returns whether "Catat ke Excel" is enabled: requires a target workbook path and
    /// at least one checked new row, with NO checked new row having yellow/red/unconfirmed fields.
    pub fn can_record_excel(&self) -> bool {
        let has_target = match self.excel_mode {
            ExcelMode::Existing => self.excel_path.is_some() && !self.selected_sheet.is_empty(),
            ExcelMode::NewFile => {
                self.new_excel_path.is_some() && !self.new_excel_sheet.trim().is_empty()
            }
        };
        if !has_target {
            return false;
        }
        let new_checked: Vec<&TableRowState> = self
            .table_rows
            .iter()
            .filter(|r| {
                r.selected_for_export
                    && matches!(r.origin, RowOrigin::NewFromLetter { .. })
                    && !r.recorded_to_excel
            })
            .collect();
        !new_checked.is_empty() && new_checked.iter().all(|r| r.can_record_to_excel())
    }

    /// Returns whether "Export Word" is enabled: at least one checked row, and every
    /// checked row is fully validated (no yellow/red fields, no unconfirmed ambiguous date,
    /// no unknown Jenis).
    pub fn can_export_word(&self) -> bool {
        let checked = self.checked_rows();
        !checked.is_empty() && checked.iter().all(|r| r.can_export_to_word())
    }

    pub fn record_checked_rows_to_excel(&mut self) -> Result<usize, String> {
        if !self.can_record_excel() {
            return Err(
                "Pastikan ada baris baru yang dicentang dan semua field kuning/merah sudah divalidasi."
                    .to_string(),
            );
        }

        let target_indices: Vec<usize> = self
            .table_rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                if r.selected_for_export && r.can_record_to_excel() {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();

        let new_rows: Vec<NewRow> = target_indices
            .iter()
            .map(|&i| self.table_rows[i].to_new_excel_row())
            .collect();

        match self.excel_mode {
            ExcelMode::Existing => {
                let path = self
                    .excel_path
                    .clone()
                    .ok_or_else(|| "File Excel belum dipilih.".to_string())?;
                let sheet = self.selected_sheet.clone();
                for nr in &new_rows {
                    append_row(&path, &sheet, nr)
                        .map_err(|e| format!("Gagal mencatat ke Excel: {e}"))?;
                }
                for &i in &target_indices {
                    self.table_rows[i].recorded_to_excel = true;
                }
                // Reload sheet so newly recorded rows and assigned No numbers appear live.
                if let Ok(reloaded) = read_sheet(&path, &sheet) {
                    self.excel_rows_raw = reloaded.rows;
                }
                let count = new_rows.len();
                self.status_message = Some(format!(
                    "{count} baris baru berhasil dicatat ke '{}' (backup otomatis dibuat).",
                    path.display()
                ));
                self.error_message = None;
                Ok(count)
            }
            ExcelMode::NewFile => {
                let path = self
                    .new_excel_path
                    .clone()
                    .ok_or_else(|| "Lokasi file Excel baru belum dipilih.".to_string())?;
                let sheet = self.new_excel_sheet.trim().to_string();
                create_new_register(&path, &sheet, &new_rows)
                    .map_err(|e| format!("Gagal membuat file Excel baru: {e}"))?;
                for &i in &target_indices {
                    self.table_rows[i].recorded_to_excel = true;
                }
                let count = new_rows.len();
                self.status_message = Some(format!(
                    "File Excel baru '{}' dibuat dengan {count} baris.",
                    path.display()
                ));
                self.error_message = None;
                Ok(count)
            }
        }
    }

    pub fn export_checked_rows_to_word(&mut self, out_path: &Path) -> Result<usize, String> {
        if !self.can_export_word() {
            return Err(
                "Export diblokir: pastikan minimal 1 baris dicentang dan tidak ada field kuning, merah, atau tanggal ambigu yang belum dikonfirmasi."
                    .to_string(),
            );
        }
        let rows: Vec<ExportRow> = self
            .checked_rows()
            .into_iter()
            .map(TableRowState::to_export_row)
            .collect();
        let count = rows.len();
        build_recap_docx(&rows, out_path)
            .map_err(|e| format!("Gagal export Word: {e}"))?;
        self.status_message = Some(format!(
            "Tabel rekap ({count} baris) berhasil diekspor ke '{}'.",
            out_path.display()
        ));
        self.error_message = None;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("crates/surat-core/tests/fixtures")
            .join(name)
    }

    #[test]
    fn uploaded_um_bbm_links_without_doubling_and_auto_opens_on_row_click() {
        let mut ws = WorkspaceState::new();
        ws.upload_letters(&[fixture("Undangan_UM_BBM.pdf")]);
        ws.load_existing_excel(&fixture(
            "Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx",
        ));

        // 32 existing rows, NO duplicate added for UM BBM because it linked to MEI row 2.
        assert_eq!(ws.table_rows.len(), 32);
        let um_idx = ws
            .table_rows
            .iter()
            .position(|r| r.file_surat == "2. Undangan UM BBM.pdf")
            .expect("UM BBM row missing");
        let um_row = &ws.table_rows[um_idx];
        assert!(um_row.is_duplicate);
        assert_eq!(um_row.linked_letter_index, Some(0));
        assert_eq!(um_row.no_surat, "13.5.8/UN32.1.1/KM/2026");
        assert_eq!(um_row.tanggal_kegiatan, "13 Mei 2026");
        assert_eq!(um_row.kepada, "Daftar Terlampir");

        // All 3 validation fields start Pending (yellow).
        assert!(um_row.has_yellow());
        assert!(!um_row.can_export_to_word());

        // Clicking UM BBM row opens paired PDF (index 0); clicking unpaired row clears PDF (None).
        ws.select_row(um_idx);
        assert_eq!(ws.selected_letter_idx, Some(0));
        ws.select_row(0); // HIMAFO has no uploaded PDF
        assert_eq!(ws.selected_letter_idx, None);

        // Clicking PDF highlights its paired Excel row.
        ws.select_letter(0);
        assert_eq!(ws.selected_row_idx, Some(um_idx));
    }

    #[test]
    fn yellow_red_and_ambiguous_date_block_export_until_confirmed() {
        let mut ws = WorkspaceState::new();
        ws.load_existing_excel(&fixture(
            "Pusat_Data_Administrasi-HMD_TEP_FIP_UM_2026.xlsx",
        ));

        // Row index 2 is Pelantikan (05/02/2026, ambiguous).
        ws.table_rows[2].selected_for_export = true;
        assert!(ws.table_rows[2].tanggal_ambiguous);
        assert!(!ws.can_export_word(), "yellow fields must block export");

        ws.table_rows[2].confirm_all_three();
        assert!(
            !ws.can_export_word(),
            "unconfirmed ambiguous date must still block export"
        );

        ws.table_rows[2].date_confirmed = true;
        assert!(ws.can_export_word(), "confirmed row should allow export");

        // Marking a mismatch (red) blocks export again.
        ws.table_rows[2].val_pengirim = FieldValidation::Mismatch;
        assert!(!ws.can_export_word(), "red mismatch must block export");
    }

    #[test]
    fn new_file_mode_creates_register_after_validation() {
        let mut ws = WorkspaceState::new();
        ws.upload_letters(&[fixture("Undangan_UM_BBM.pdf")]);
        let out_dir = std::env::temp_dir().join("surat_entrier_ui_state_test");
        let _ = std::fs::remove_dir_all(&out_dir);
        let new_xlsx = out_dir.join("register_baru.xlsx");
        ws.set_new_excel_target(new_xlsx.clone());

        assert_eq!(ws.table_rows.len(), 1);
        assert!(matches!(
            ws.table_rows[0].origin,
            RowOrigin::NewFromLetter { .. }
        ));
        assert!(!ws.can_record_excel(), "yellow fields must block Catat");

        ws.table_rows[0].pengirim = "Fakultas".to_string();
        ws.table_rows[0].confirm_all_three();
        assert!(ws.can_record_excel());

        let recorded = ws.record_checked_rows_to_excel().unwrap();
        assert_eq!(recorded, 1);
        let loaded = read_sheet(&new_xlsx, "SURAT MASUK").unwrap();
        assert_eq!(loaded.rows.len(), 1);
        assert_eq!(loaded.rows[0].pengirim, "Fakultas");
        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
