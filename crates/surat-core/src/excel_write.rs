use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Local;
use quick_xml::events::Event;
use quick_xml::{Reader as XmlReader, XmlVersion};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::linking::{parse_date_str, parse_indonesian_month};
use crate::model::{CoreError, NewRow, Result, Row};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Returns max `No` in `rows_in_month` + 1, or 1 when empty.
pub fn next_no(rows_in_month: &[Row]) -> u32 {
    rows_in_month
        .iter()
        .filter_map(|r| r.no)
        .max()
        .map(|m| m + 1)
        .unwrap_or(1)
}

/// Safely appends a new row to an existing `.xlsx` workbook:
/// 1. Validates the target sheet has recognized register columns (never corrupts non-register sheets).
/// 2. Creates a timestamped backup `<stem>.bak-<timestamp>.xlsx` beside the original.
/// 3. Modifies only the target worksheet XML dynamically based on its detected header row & columns
///    (untouched sheets, drawings, styles, and sharedStrings are raw-copied byte-for-byte).
/// 4. Writes to a temporary file in the same directory and atomically renames over `path`.
pub fn append_row(path: &Path, sheet_name: &str, row: &NewRow) -> Result<()> {
    if !path.exists() {
        return Err(CoreError::ExcelWrite(format!(
            "workbook does not exist: {}",
            path.display()
        )));
    }

    let src_file = File::open(path)?;
    let mut src_zip =
        ZipArchive::new(src_file).map_err(|e| CoreError::ExcelWrite(e.to_string()))?;

    let sheet_xml_path = resolve_sheet_xml_path(&mut src_zip, sheet_name)
        .ok_or_else(|| CoreError::SheetNotFound(sheet_name.to_string()))?;
    let shared_strings = read_shared_strings(&mut src_zip).unwrap_or_default();

    let mut sheet_xml = String::new();
    src_zip
        .by_name(&sheet_xml_path)
        .map_err(|e| CoreError::ExcelWrite(e.to_string()))?
        .read_to_string(&mut sheet_xml)?;

    // Validate & transform BEFORE creating backup / writing anything to disk.
    let updated_sheet_xml = insert_row_into_sheet_xml(&sheet_xml, &shared_strings, row)?;
    let _backup_path = create_backup(path)?;

    let tmp_path = temp_sibling_path(path)?;
    {
        let out_file = File::create(&tmp_path)?;
        let mut writer = ZipWriter::new(out_file);

        for i in 0..src_zip.len() {
            let entry = src_zip
                .by_index(i)
                .map_err(|e| CoreError::ExcelWrite(e.to_string()))?;
            if entry.name() == sheet_xml_path {
                let options = SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Deflated);
                writer
                    .start_file(&sheet_xml_path, options)
                    .map_err(|e| CoreError::ExcelWrite(e.to_string()))?;
                writer.write_all(updated_sheet_xml.as_bytes())?;
            } else {
                writer
                    .raw_copy_file(entry)
                    .map_err(|e| CoreError::ExcelWrite(e.to_string()))?;
            }
        }
        writer
            .finish()
            .map_err(|e| CoreError::ExcelWrite(e.to_string()))?;
    }

    // Close the source archive handle before renaming over `path` (required on Windows).
    drop(src_zip);
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Creates a brand-new `.xlsx` register with the same structure as `SURAT MASUK`:
/// title row 1, merged header rows 4-5, columns A..G, data starting at row 6.
/// Input rows are sorted chronologically by date/month so interleaved months never fragment.
pub fn create_new_register(path: &Path, sheet_name: &str, rows: &[NewRow]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let tmp_path = temp_sibling_path(path)?;
    {
        let out_file = File::create(&tmp_path)?;
        let mut writer = ZipWriter::new(out_file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        write_zip_entry(&mut writer, "[Content_Types].xml", CONTENT_TYPES_XML, opts)?;
        write_zip_entry(&mut writer, "_rels/.rels", ROOT_RELS_XML, opts)?;
        write_zip_entry(
            &mut writer,
            "xl/workbook.xml",
            &build_workbook_xml(sheet_name),
            opts,
        )?;
        write_zip_entry(
            &mut writer,
            "xl/_rels/workbook.xml.rels",
            WORKBOOK_RELS_XML,
            opts,
        )?;
        write_zip_entry(&mut writer, "xl/styles.xml", MINIMAL_STYLES_XML, opts)?;
        write_zip_entry(
            &mut writer,
            "xl/worksheets/sheet1.xml",
            &build_new_register_sheet_xml(sheet_name, rows),
            opts,
        )?;

        writer
            .finish()
            .map_err(|e| CoreError::ExcelWrite(e.to_string()))?;
    }

    fs::rename(&tmp_path, path)?;
    Ok(())
}

fn create_backup(path: &Path) -> Result<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "workbook".to_string());
    let stamp = Local::now().format("%Y%m%d-%H%M%S%.3f");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut candidate = parent.join(format!("{stem}.bak-{stamp}.xlsx"));
    if candidate.exists() {
        candidate = parent.join(format!("{stem}.bak-{stamp}-{seq}.xlsx"));
    }
    fs::copy(path, &candidate)?;
    Ok(candidate)
}

fn temp_sibling_path(path: &Path) -> Result<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "workbook.xlsx".to_string());
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    Ok(parent.join(format!(".{name}.tmp-{}-{seq}", std::process::id())))
}

fn write_zip_entry(
    writer: &mut ZipWriter<File>,
    name: &str,
    content: &str,
    opts: SimpleFileOptions,
) -> Result<()> {
    writer
        .start_file(name, opts)
        .map_err(|e| CoreError::ExcelWrite(e.to_string()))?;
    writer.write_all(content.as_bytes())?;
    Ok(())
}

#[derive(Debug, Clone)]
struct ParsedCell {
    style: Option<String>,
    text_value: String,
    numeric_value: Option<u32>,
}

#[derive(Debug, Clone)]
struct ParsedRow {
    row_num: u32,
    cells: BTreeMap<u32, ParsedCell>,
}

#[derive(Debug, Clone, Copy)]
struct MergeRange {
    start_col: u32,
    start_row: u32,
    end_col: u32,
    end_row: u32,
}

impl MergeRange {
    fn parse(r: &str) -> Option<Self> {
        let (a, b) = r.split_once(':')?;
        let (sr, sc) = parse_a1(a)?;
        let (er, ec) = parse_a1(b)?;
        Some(Self {
            start_col: sc,
            start_row: sr,
            end_col: ec,
            end_row: er,
        })
    }

    fn format(&self) -> String {
        format!(
            "{}{}:{}{}",
            col_to_letters(self.start_col),
            self.start_row,
            col_to_letters(self.end_col),
            self.end_row
        )
    }
}

#[derive(Debug, Clone)]
struct MonthGroup {
    label: String,
    canonical_month: Option<u32>,
    start_row: u32,
    end_row: u32,
}

/// 1-based column indices dynamically mapped from the target sheet's header row.
#[derive(Debug, Clone, Default)]
struct WriteColMap {
    bulan: Option<u32>,
    tanggal: Option<u32>,
    no: Option<u32>,
    jenis: Option<u32>,
    nama_kegiatan: Option<u32>,
    pengirim: Option<u32>,
    file_surat: Option<u32>,
}

impl WriteColMap {
    fn data_cols(&self) -> Vec<u32> {
        [
            self.tanggal,
            self.no,
            self.jenis,
            self.nama_kegiatan,
            self.pengirim,
            self.file_surat,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn writable_field_count(&self) -> usize {
        [
            self.tanggal.is_some(),
            self.jenis.is_some(),
            self.nama_kegiatan.is_some(),
            self.pengirim.is_some(),
            self.file_surat.is_some(),
        ]
        .into_iter()
        .filter(|&b| b)
        .count()
    }
}

fn detect_write_header(parsed_rows: &BTreeMap<u32, ParsedRow>) -> Result<(u32, WriteColMap)> {
    let mut best_row: Option<u32> = None;
    let mut best_score = 0usize;

    for (&r_num, pr) in parsed_rows.range(1..=15) {
        let mut score = 0usize;
        let mut seen = [false; 7];
        for c in pr.cells.values() {
            let h = c.text_value.trim().to_lowercase();
            if h.is_empty() || h.len() > 40 {
                continue;
            }
            if !seen[0] && h == "bulan" {
                seen[0] = true;
                score += 1;
            } else if !seen[1] && (h.contains("tanggal") || h == "tgl" || h.starts_with("tgl ")) {
                seen[1] = true;
                score += 2;
            } else if !seen[2] && (h == "no" || h == "no." || h == "nomor") {
                seen[2] = true;
                score += 1;
            } else if !seen[3] && (h.contains("jenis") || h == "hal" || h == "perihal") {
                seen[3] = true;
                score += 2;
            } else if !seen[4]
                && (h.contains("nama kegiatan") || h == "kegiatan" || h == "acara" || h.contains("uraian"))
            {
                seen[4] = true;
                score += 2;
            } else if !seen[5]
                && (h.contains("pengirim") || h.contains("instansi") || h.contains("pengaju") || h.contains("asal"))
            {
                seen[5] = true;
                score += 2;
            } else if !seen[6] && (h.contains("file") || h.contains("berkas")) {
                seen[6] = true;
                score += 2;
            }
        }
        if score > best_score {
            best_score = score;
            best_row = Some(r_num);
        }
    }

    let header_row = best_row.ok_or_else(|| {
        CoreError::ExcelWrite("Sheet tidak memiliki baris header register surat.".to_string())
    })?;

    // Collect headers from header_row, merging short vertically-merged labels from header_row - 1 (e.g. A4="Bulan").
    let mut headers: BTreeMap<u32, String> = BTreeMap::new();
    if let Some(pr) = parsed_rows.get(&header_row) {
        for (&col, c) in &pr.cells {
            let t = c.text_value.trim();
            if !t.is_empty() {
                headers.insert(col, t.to_lowercase());
            }
        }
    }
    if header_row > 1 {
        if let Some(prev) = parsed_rows.get(&(header_row - 1)) {
            for (&col, c) in &prev.cells {
                if !headers.contains_key(&col) {
                    let t = c.text_value.trim();
                    if !t.is_empty() && t.len() <= 24 {
                        headers.insert(col, t.to_lowercase());
                    }
                }
            }
        }
    }

    let find = |pred: fn(&str) -> bool| -> Option<u32> {
        headers.iter().find_map(|(&col, h)| if pred(h) { Some(col) } else { None })
    };

    let resmi_file = find(|h| h.contains("resmi") && h.contains("file"));
    let draft_file = find(|h| h.contains("draft") && h.contains("file"));
    let generic_file = find(|h| h.contains("file surat") || h == "file" || h.contains("berkas"));

    let map = WriteColMap {
        bulan: find(|h| h == "bulan"),
        tanggal: find(|h| h.contains("tanggal") || h == "tgl" || h.starts_with("tgl ")),
        no: find(|h| h == "no" || h == "no." || h == "nomor"),
        jenis: find(|h| h.contains("jenis") || h == "hal" || h == "perihal"),
        nama_kegiatan: find(|h| {
            h.contains("nama kegiatan") || h == "kegiatan" || h == "acara" || h.contains("uraian")
        }),
        pengirim: find(|h| h.contains("pengirim") || h.contains("instansi") || h.contains("asal"))
            .or_else(|| find(|h| h.contains("pengaju"))),
        file_surat: resmi_file.or(generic_file).or(draft_file),
    };

    if map.writable_field_count() < 2 {
        return Err(CoreError::ExcelWrite(
            "Sheet tidak memiliki kolom register surat yang dikenali untuk pencatatan.".to_string(),
        ));
    }

    Ok((header_row, map))
}

fn insert_row_into_sheet_xml(
    xml: &str,
    shared_strings: &[String],
    new_row: &NewRow,
) -> Result<String> {
    let parsed_rows = parse_sheet_rows(xml, shared_strings)?;
    let merges = parse_merge_cells(xml);
    let (header_row, col_map) = detect_write_header(&parsed_rows)?;
    let data_start = header_row + 1;
    let data_cols = col_map.data_cols();

    let max_data_row = parsed_rows
        .values()
        .filter(|r| {
            r.row_num >= data_start
                && data_cols.iter().any(|col| {
                    r.cells
                        .get(col)
                        .map(|c| !c.text_value.trim().is_empty())
                        .unwrap_or(false)
                })
        })
        .map(|r| r.row_num)
        .max()
        .unwrap_or(header_row);

    // Branch 1: Generic sheet without a `Bulan` column -> append directly after last data row.
    let Some(bulan_col) = col_map.bulan else {
        let mut max_no: u32 = 0;
        if let Some(no_col) = col_map.no {
            for r in parsed_rows.values().filter(|r| r.row_num >= data_start) {
                if let Some(n) = r.cells.get(&no_col).and_then(|c| c.numeric_value) {
                    max_no = max_no.max(n);
                }
            }
        }
        let append_at = max_data_row + 1;
        let styles = extract_row_styles(&parsed_rows, max_data_row, Some(max_data_row), &col_map);
        return write_row_cells_in_xml(
            xml,
            append_at,
            &col_map,
            None,
            max_no + 1,
            new_row,
            &styles,
        );
    };

    // Branch 2: Sheet with a `Bulan` column -> detect existing month groups and their merged spans.
    let target_month = parse_indonesian_month(&new_row.bulan);
    let target_label_lower = new_row.bulan.trim().to_lowercase();

    let mut month_starts: Vec<(u32, String)> = parsed_rows
        .values()
        .filter(|r| r.row_num >= data_start)
        .filter_map(|r| {
            r.cells
                .get(&bulan_col)
                .map(|c| c.text_value.trim())
                .filter(|s| !s.is_empty())
                .map(|s| (r.row_num, s.to_string()))
        })
        .collect();
    month_starts.sort_by_key(|(r, _)| *r);

    let max_occupied_row = parsed_rows
        .values()
        .filter(|r| {
            r.row_num >= data_start
                && (data_cols.iter().any(|col| {
                    r.cells
                        .get(col)
                        .map(|c| !c.text_value.trim().is_empty())
                        .unwrap_or(false)
                }) || r
                    .cells
                    .get(&bulan_col)
                    .map(|c| !c.text_value.trim().is_empty())
                    .unwrap_or(false))
        })
        .map(|r| r.row_num)
        .max()
        .unwrap_or(header_row);

    let mut groups: Vec<MonthGroup> = Vec::new();
    for (idx, (start_row, label)) in month_starts.iter().enumerate() {
        let merged_end = merges
            .iter()
            .find(|m| m.start_col == bulan_col && m.end_col == bulan_col && m.start_row == *start_row)
            .map(|m| m.end_row);
        let next_start = month_starts.get(idx + 1).map(|(r, _)| r.saturating_sub(1));
        let end_row = merged_end
            .or(next_start)
            .unwrap_or_else(|| max_occupied_row.max(*start_row));
        groups.push(MonthGroup {
            label: label.clone(),
            canonical_month: parse_indonesian_month(label),
            start_row: *start_row,
            end_row,
        });
    }

    let matched_group = groups.iter().find(|g| {
        if let (Some(tm), Some(gm)) = (target_month, g.canonical_month) {
            tm == gm
        } else {
            g.label.trim().to_lowercase() == target_label_lower
        }
    });

    match matched_group {
        Some(group) => {
            let mut max_no: u32 = 0;
            let mut last_data_row: Option<u32> = None;
            for r_num in group.start_row..=group.end_row {
                if let Some(pr) = parsed_rows.get(&r_num) {
                    let has_data = data_cols.iter().any(|col| {
                        pr.cells
                            .get(col)
                            .map(|c| !c.text_value.trim().is_empty())
                            .unwrap_or(false)
                    });
                    if has_data {
                        last_data_row = Some(r_num);
                        if let Some(no_col) = col_map.no {
                            if let Some(n) = pr.cells.get(&no_col).and_then(|c| c.numeric_value) {
                                max_no = max_no.max(n);
                            }
                        }
                    }
                }
            }
            let assigned_no = max_no + 1;

            let candidate_slot = match last_data_row {
                None => Some(group.start_row),
                Some(last) if last < group.end_row => Some(last + 1),
                Some(_) => None,
            };

            if let Some(slot_row) = candidate_slot {
                let styles = extract_row_styles(&parsed_rows, slot_row, last_data_row, &col_map);
                write_row_cells_in_xml(
                    xml,
                    slot_row,
                    &col_map,
                    None,
                    assigned_no,
                    new_row,
                    &styles,
                )
            } else {
                let insert_at = group.end_row + 1;
                let styles =
                    extract_row_styles(&parsed_rows, group.end_row, Some(group.end_row), &col_map);
                let shifted =
                    shift_rows_and_merges_down(xml, insert_at, Some((bulan_col, group.start_row)))?;
                write_row_cells_in_xml(
                    &shifted,
                    insert_at,
                    &col_map,
                    None,
                    assigned_no,
                    new_row,
                    &styles,
                )
            }
        }
        None => {
            // New month not present yet: NEVER write inside another month's merged span.
            // If a chronologically later group exists (e.g. JULY at row 41 for JUNI), insert
            // right before that group and shift rows/merges/hyperlinks down.
            let later_group = target_month.and_then(|tm| {
                groups
                    .iter()
                    .find(|g| g.canonical_month.map(|gm| gm > tm).unwrap_or(false))
            });

            if let Some(next_g) = later_group {
                let insert_at = next_g.start_row;
                let style_src = next_g.start_row.saturating_sub(1).max(data_start);
                let styles = extract_row_styles(&parsed_rows, style_src, Some(next_g.start_row), &col_map);
                let shifted = shift_rows_and_merges_down(xml, insert_at, None)?;
                write_row_cells_in_xml(
                    &shifted,
                    insert_at,
                    &col_map,
                    Some(new_row.bulan.as_str()),
                    1,
                    new_row,
                    &styles,
                )
            } else {
                let max_group_end = groups.iter().map(|g| g.end_row).max().unwrap_or(header_row);
                let append_at = max_occupied_row.max(max_group_end) + 1;
                let style_src = max_occupied_row.max(data_start);
                let styles = extract_row_styles(&parsed_rows, style_src, Some(max_data_row), &col_map);
                write_row_cells_in_xml(
                    xml,
                    append_at,
                    &col_map,
                    Some(new_row.bulan.as_str()),
                    1,
                    new_row,
                    &styles,
                )
            }
        }
    }
}

fn extract_row_styles(
    rows: &BTreeMap<u32, ParsedRow>,
    primary_row: u32,
    fallback_row: Option<u32>,
    col_map: &WriteColMap,
) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let cols = [
        col_map.bulan,
        col_map.tanggal,
        col_map.no,
        col_map.jenis,
        col_map.nama_kegiatan,
        col_map.pengirim,
        col_map.file_surat,
    ];
    for col in cols.into_iter().flatten() {
        let style = rows
            .get(&primary_row)
            .and_then(|r| r.cells.get(&col))
            .and_then(|c| c.style.clone())
            .or_else(|| {
                fallback_row
                    .and_then(|fr| rows.get(&fr))
                    .and_then(|r| r.cells.get(&col))
                    .and_then(|c| c.style.clone())
            });
        if let Some(s) = style {
            map.insert(col, s);
        }
    }
    map
}

fn build_dynamic_cells_map(
    row_num: u32,
    col_map: &WriteColMap,
    month_label: Option<&str>,
    no_val: u32,
    new_row: &NewRow,
    styles: &HashMap<u32, String>,
) -> BTreeMap<u32, String> {
    let mut cells = BTreeMap::new();
    if let (Some(col), Some(bulan)) = (col_map.bulan, month_label) {
        cells.insert(
            col,
            inline_str_cell(&col_to_letters(col), row_num, styles.get(&col).map(String::as_str), bulan),
        );
    }
    if let Some(col) = col_map.tanggal {
        cells.insert(
            col,
            inline_str_cell(
                &col_to_letters(col),
                row_num,
                styles.get(&col).map(String::as_str),
                &new_row.tanggal_masuk_text,
            ),
        );
    }
    if let Some(col) = col_map.no {
        cells.insert(
            col,
            number_cell(&col_to_letters(col), row_num, styles.get(&col).map(String::as_str), no_val),
        );
    }
    if let Some(col) = col_map.jenis {
        cells.insert(
            col,
            inline_str_cell(
                &col_to_letters(col),
                row_num,
                styles.get(&col).map(String::as_str),
                &new_row.jenis,
            ),
        );
    }
    if let Some(col) = col_map.nama_kegiatan {
        cells.insert(
            col,
            inline_str_cell(
                &col_to_letters(col),
                row_num,
                styles.get(&col).map(String::as_str),
                &new_row.nama_kegiatan,
            ),
        );
    }
    if let Some(col) = col_map.pengirim {
        cells.insert(
            col,
            inline_str_cell(
                &col_to_letters(col),
                row_num,
                styles.get(&col).map(String::as_str),
                &new_row.pengirim,
            ),
        );
    }
    if let Some(col) = col_map.file_surat {
        cells.insert(
            col,
            inline_str_cell(
                &col_to_letters(col),
                row_num,
                styles.get(&col).map(String::as_str),
                &new_row.file_surat,
            ),
        );
    }
    cells
}

fn write_row_cells_in_xml(
    xml: &str,
    target_row: u32,
    col_map: &WriteColMap,
    month_label_to_write: Option<&str>,
    no_val: u32,
    new_row: &NewRow,
    styles: &HashMap<u32, String>,
) -> Result<String> {
    let new_cells_map =
        build_dynamic_cells_map(target_row, col_map, month_label_to_write, no_val, new_row, styles);

    if let Some((row_start, row_end, is_self_closing, open_tag)) = find_row_span(xml, target_row) {
        let merged_inner = if is_self_closing {
            new_cells_map.values().cloned().collect::<String>()
        } else {
            let inner = &xml[row_start + open_tag.len()..row_end - "</row>".len()];
            merge_row_cells_in_order(inner, &new_cells_map)
        };
        let replacement = if is_self_closing {
            let trimmed_open = open_tag.trim_end_matches("/>");
            format!("{trimmed_open}>{merged_inner}</row>")
        } else {
            format!("{open_tag}{merged_inner}</row>")
        };
        let mut out = String::with_capacity(xml.len() + replacement.len());
        out.push_str(&xml[..row_start]);
        out.push_str(&replacement);
        out.push_str(&xml[row_end..]);
        return Ok(out);
    }

    let cells_xml: String = new_cells_map.values().cloned().collect();
    let row_xml = format!(r#"<row r="{target_row}">{cells_xml}</row>"#);
    if let Some(pos) = find_row_insert_position(xml, target_row) {
        let mut out = String::with_capacity(xml.len() + row_xml.len());
        out.push_str(&xml[..pos]);
        out.push_str(&row_xml);
        out.push_str(&xml[pos..]);
        return Ok(out);
    }

    Err(CoreError::ExcelWrite(
        "could not locate <sheetData> in worksheet XML".to_string(),
    ))
}

/// Merges existing cells inside a `<row>` with newly written cells in strict ascending column order,
/// preserving untouched columns (such as column A month label, column E Tujuan on SURAT KELUAR, or H..M).
fn merge_row_cells_in_order(inner: &str, updates: &BTreeMap<u32, String>) -> String {
    let mut combined: BTreeMap<u32, String> = BTreeMap::new();
    let mut cursor = 0usize;

    while let Some(rel) = inner[cursor..].find("<c ") {
        let start = cursor + rel;
        let Some(tag_end_rel) = inner[start..].find('>') else {
            break;
        };
        let open_end = start + tag_end_rel + 1;
        let self_closing = inner[start..open_end].ends_with("/>");
        let cell_end = if self_closing {
            open_end
        } else {
            match inner[open_end..].find("</c>") {
                Some(p) => open_end + p + "</c>".len(),
                None => inner.len(),
            }
        };

        let open_tag = &inner[start..open_end];
        if let Some((_, col_idx)) = extract_attr(open_tag, "r").and_then(|r| parse_a1(&r)) {
            combined.insert(col_idx, inner[start..cell_end].to_string());
        }
        cursor = cell_end;
    }

    for (&col, cell_xml) in updates {
        combined.insert(col, cell_xml.clone());
    }

    combined.into_values().collect()
}

fn inline_str_cell(col: &str, row: u32, style: Option<&str>, text: &str) -> String {
    let s_attr = style.map(|s| format!(r#" s="{s}""#)).unwrap_or_default();
    let escaped = xml_escape(text);
    let space_attr = if text.starts_with(' ') || text.ends_with(' ') {
        r#" xml:space="preserve""#
    } else {
        ""
    };
    format!(
        r#"<c r="{col}{row}"{s_attr} t="inlineStr"><is><t{space_attr}>{escaped}</t></is></c>"#
    )
}

fn number_cell(col: &str, row: u32, style: Option<&str>, val: u32) -> String {
    let s_attr = style.map(|s| format!(r#" s="{s}""#)).unwrap_or_default();
    format!(r#"<c r="{col}{row}"{s_attr}><v>{val}</v></c>"#)
}

/// Shifts all `<row r="R">` with `R >= insert_at` down by 1 (updating cell `r` references),
/// updates `<mergeCells>`, and updates `<hyperlinks>` refs on shifted rows.
fn shift_rows_and_merges_down(
    xml: &str,
    insert_at: u32,
    expand_group: Option<(u32, u32)>,
) -> Result<String> {
    let mut shifted = shift_sheet_data_rows(xml, insert_at);
    shifted = shift_merge_cells(&shifted, insert_at, expand_group);
    shifted = shift_hyperlinks(&shifted, insert_at);
    Ok(shifted)
}

fn shift_sheet_data_rows(xml: &str, insert_at: u32) -> String {
    let Some(sd_start) = xml.find("<sheetData") else {
        return xml.to_string();
    };
    let Some(sd_end_rel) = xml[sd_start..].find("</sheetData>") else {
        return xml.to_string();
    };
    let sd_end = sd_start + sd_end_rel + "</sheetData>".len();
    let sd = &xml[sd_start..sd_end];

    let mut new_sd = String::with_capacity(sd.len() + 256);
    let mut cursor = 0usize;
    while let Some(rel) = sd[cursor..].find("<row ") {
        let start = cursor + rel;
        new_sd.push_str(&sd[cursor..start]);

        let Some(tag_end_rel) = sd[start..].find('>') else {
            new_sd.push_str(&sd[start..]);
            cursor = sd.len();
            break;
        };
        let open_end = start + tag_end_rel + 1;
        let self_closing = sd[start..open_end].ends_with("/>");
        let row_end = if self_closing {
            open_end
        } else {
            match sd[open_end..].find("</row>") {
                Some(p) => open_end + p + "</row>".len(),
                None => sd.len(),
            }
        };

        let open_tag = &sd[start..open_end];
        let row_num = extract_attr(open_tag, "r")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);

        if row_num >= insert_at {
            let chunk = &sd[start..row_end];
            new_sd.push_str(&increment_row_chunk(chunk, row_num));
        } else {
            new_sd.push_str(&sd[start..row_end]);
        }
        cursor = row_end;
    }
    new_sd.push_str(&sd[cursor..]);

    let mut out = String::with_capacity(xml.len() + 256);
    out.push_str(&xml[..sd_start]);
    out.push_str(&new_sd);
    out.push_str(&xml[sd_end..]);
    out
}

fn increment_row_chunk(chunk: &str, old_row: u32) -> String {
    let new_row = old_row + 1;
    let old_r_attr = format!(r#"r="{old_row}""#);
    let new_r_attr = format!(r#"r="{new_row}""#);

    let out = chunk.replacen(&old_r_attr, &new_r_attr, 1);
    let mut rebuilt = String::with_capacity(out.len() + 32);
    let mut cursor = 0usize;
    while let Some(rel) = out[cursor..].find("<c ") {
        let start = cursor + rel;
        rebuilt.push_str(&out[cursor..start]);
        let Some(tag_end_rel) = out[start..].find('>') else {
            rebuilt.push_str(&out[start..]);
            cursor = out.len();
            break;
        };
        let open_end = start + tag_end_rel + 1;
        let open_tag = &out[start..open_end];
        if let Some(cell_ref) = extract_attr(open_tag, "r") {
            if let Some((r, c)) = parse_a1(&cell_ref) {
                if r == old_row {
                    let old_attr = format!(r#"r="{cell_ref}""#);
                    let new_attr = format!(r#"r="{}{new_row}""#, col_to_letters(c));
                    rebuilt.push_str(&open_tag.replacen(&old_attr, &new_attr, 1));
                    cursor = open_end;
                    continue;
                }
            }
        }
        rebuilt.push_str(open_tag);
        cursor = open_end;
    }
    rebuilt.push_str(&out[cursor..]);
    rebuilt
}

fn shift_merge_cells(xml: &str, insert_at: u32, expand_group: Option<(u32, u32)>) -> String {
    let Some(mc_start) = xml.find("<mergeCells") else {
        return xml.to_string();
    };
    let Some(mc_end_rel) = xml[mc_start..].find("</mergeCells>") else {
        return xml.to_string();
    };
    let mc_end = mc_start + mc_end_rel + "</mergeCells>".len();
    let mc = &xml[mc_start..mc_end];

    let mut updated = String::with_capacity(mc.len() + 64);
    let mut cursor = 0usize;
    while let Some(rel) = mc[cursor..].find("<mergeCell ") {
        let start = cursor + rel;
        updated.push_str(&mc[cursor..start]);
        let Some(end_rel) = mc[start..].find('>') else {
            updated.push_str(&mc[start..]);
            cursor = mc.len();
            break;
        };
        let tag_end = start + end_rel + 1;
        let tag = &mc[start..tag_end];
        if let Some(ref_val) = extract_attr(tag, "ref") {
            if let Some(mut mr) = MergeRange::parse(&ref_val) {
                if let Some((b_col, g_start)) = expand_group {
                    if mr.start_row == g_start
                        && mr.start_col == b_col
                        && mr.end_col == b_col
                        && mr.end_row + 1 == insert_at
                    {
                        mr.end_row += 1;
                    } else if mr.start_row >= insert_at {
                        mr.start_row += 1;
                        mr.end_row += 1;
                    } else if mr.end_row >= insert_at {
                        mr.end_row += 1;
                    }
                } else if mr.start_row >= insert_at {
                    mr.start_row += 1;
                    mr.end_row += 1;
                } else if mr.end_row >= insert_at {
                    mr.end_row += 1;
                }
                let old_attr = format!(r#"ref="{ref_val}""#);
                let new_attr = format!(r#"ref="{}""#, mr.format());
                updated.push_str(&tag.replacen(&old_attr, &new_attr, 1));
                cursor = tag_end;
                continue;
            }
        }
        updated.push_str(tag);
        cursor = tag_end;
    }
    updated.push_str(&mc[cursor..]);

    let mut out = String::with_capacity(xml.len() + 64);
    out.push_str(&xml[..mc_start]);
    out.push_str(&updated);
    out.push_str(&xml[mc_end..]);
    out
}

fn shift_hyperlinks(xml: &str, insert_at: u32) -> String {
    let Some(hl_start) = xml.find("<hyperlinks") else {
        return xml.to_string();
    };
    let Some(hl_end_rel) = xml[hl_start..].find("</hyperlinks>") else {
        return xml.to_string();
    };
    let hl_end = hl_start + hl_end_rel + "</hyperlinks>".len();
    let hl = &xml[hl_start..hl_end];

    let mut updated = String::with_capacity(hl.len() + 64);
    let mut cursor = 0usize;
    while let Some(rel) = hl[cursor..].find("<hyperlink ") {
        let start = cursor + rel;
        updated.push_str(&hl[cursor..start]);
        let Some(end_rel) = hl[start..].find('>') else {
            updated.push_str(&hl[start..]);
            cursor = hl.len();
            break;
        };
        let tag_end = start + end_rel + 1;
        let tag = &hl[start..tag_end];
        if let Some(ref_val) = extract_attr(tag, "ref") {
            let shifted_ref = if let Some(mut mr) = MergeRange::parse(&ref_val) {
                if mr.start_row >= insert_at {
                    mr.start_row += 1;
                }
                if mr.end_row >= insert_at {
                    mr.end_row += 1;
                }
                Some(mr.format())
            } else if let Some((r, c)) = parse_a1(&ref_val) {
                if r >= insert_at {
                    Some(format!("{}{}", col_to_letters(c), r + 1))
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(new_ref) = shifted_ref {
                let old_attr = format!(r#"ref="{ref_val}""#);
                let new_attr = format!(r#"ref="{new_ref}""#);
                updated.push_str(&tag.replacen(&old_attr, &new_attr, 1));
                cursor = tag_end;
                continue;
            }
        }
        updated.push_str(tag);
        cursor = tag_end;
    }
    updated.push_str(&hl[cursor..]);

    let mut out = String::with_capacity(xml.len() + 64);
    out.push_str(&xml[..hl_start]);
    out.push_str(&updated);
    out.push_str(&xml[hl_end..]);
    out
}

fn find_row_span(xml: &str, target_row: u32) -> Option<(usize, usize, bool, String)> {
    let sd_start = xml.find("<sheetData")?;
    let sd_end = sd_start + xml[sd_start..].find("</sheetData>")?;
    let sd = &xml[sd_start..sd_end];

    let mut cursor = 0usize;
    while let Some(rel) = sd[cursor..].find("<row ") {
        let start = cursor + rel;
        let tag_end_rel = sd[start..].find('>')?;
        let open_end = start + tag_end_rel + 1;
        let open_tag = &sd[start..open_end];
        let self_closing = open_tag.ends_with("/>");
        let row_end = if self_closing {
            open_end
        } else {
            open_end + sd[open_end..].find("</row>")? + "</row>".len()
        };

        if let Some(r) = extract_attr(open_tag, "r").and_then(|v| v.parse::<u32>().ok()) {
            if r == target_row {
                return Some((
                    sd_start + start,
                    sd_start + row_end,
                    self_closing,
                    open_tag.to_string(),
                ));
            }
        }
        cursor = row_end;
    }
    None
}

fn find_row_insert_position(xml: &str, target_row: u32) -> Option<usize> {
    let sd_start = xml.find("<sheetData")?;
    let sd_close = sd_start + xml[sd_start..].find("</sheetData>")?;
    let sd = &xml[sd_start..sd_close];

    let mut cursor = 0usize;
    while let Some(rel) = sd[cursor..].find("<row ") {
        let start = cursor + rel;
        let tag_end_rel = sd[start..].find('>')?;
        let open_end = start + tag_end_rel + 1;
        let open_tag = &sd[start..open_end];
        if let Some(r) = extract_attr(open_tag, "r").and_then(|v| v.parse::<u32>().ok()) {
            if r > target_row {
                return Some(sd_start + start);
            }
        }
        cursor = open_end;
    }
    Some(sd_close)
}

fn extract_attr(tag: &str, attr_name: &str) -> Option<String> {
    let pat = format!(r#"{attr_name}=""#);
    let mut search_from = 0usize;
    while let Some(pos) = tag[search_from..].find(&pat) {
        let abs = search_from + pos;
        let preceded_by_ws = abs == 0
            || tag.as_bytes()[abs - 1].is_ascii_whitespace()
            || tag.as_bytes()[abs - 1] == b'<';
        if preceded_by_ws {
            let val_start = abs + pat.len();
            let val_end = tag[val_start..].find('"')?;
            return Some(tag[val_start..val_start + val_end].to_string());
        }
        search_from = abs + pat.len();
    }
    None
}

fn parse_sheet_rows(xml: &str, shared_strings: &[String]) -> Result<BTreeMap<u32, ParsedRow>> {
    let mut reader = XmlReader::from_str(xml);
    let mut rows: BTreeMap<u32, ParsedRow> = BTreeMap::new();

    let mut current_row_num: Option<u32> = None;
    let mut current_cell_ref: Option<(u32, u32)> = None;
    let mut current_cell_type = String::new();
    let mut current_cell_style: Option<String> = None;
    let mut in_v = false;
    let mut in_is_t = false;
    let mut buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "row" => {
                    for attr in e.attributes().flatten() {
                        if local_name(attr.key.as_ref()) == "r" {
                            if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
                                if let Ok(rn) = val.parse::<u32>() {
                                    current_row_num = Some(rn);
                                    rows.entry(rn).or_insert_with(|| ParsedRow {
                                        row_num: rn,
                                        cells: BTreeMap::new(),
                                    });
                                }
                            }
                        }
                    }
                }
                "c" if current_row_num.is_some() => {
                    current_cell_ref = None;
                    current_cell_type.clear();
                    current_cell_style = None;
                    buf.clear();
                    for attr in e.attributes().flatten() {
                        let key = local_name(attr.key.as_ref());
                        if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
                            match key {
                                "r" => current_cell_ref = parse_a1(&val),
                                "t" => current_cell_type = val.into_owned(),
                                "s" => current_cell_style = Some(val.into_owned()),
                                _ => {}
                            }
                        }
                    }
                }
                "v" if current_cell_ref.is_some() => {
                    in_v = true;
                    buf.clear();
                }
                "t" if current_cell_ref.is_some() => {
                    in_is_t = true;
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                "row" => {
                    for attr in e.attributes().flatten() {
                        if local_name(attr.key.as_ref()) == "r" {
                            if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
                                if let Ok(rn) = val.parse::<u32>() {
                                    rows.entry(rn).or_insert_with(|| ParsedRow {
                                        row_num: rn,
                                        cells: BTreeMap::new(),
                                    });
                                }
                            }
                        }
                    }
                }
                "c" if current_row_num.is_some() => {
                    let mut coord = None;
                    let mut style = None;
                    for attr in e.attributes().flatten() {
                        let key = local_name(attr.key.as_ref());
                        if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
                            if key == "r" {
                                coord = parse_a1(&val);
                            } else if key == "s" {
                                style = Some(val.into_owned());
                            }
                        }
                    }
                    if let (Some(rn), Some((_, c))) = (current_row_num, coord) {
                        if let Some(pr) = rows.get_mut(&rn) {
                            pr.cells.insert(
                                c,
                                ParsedCell {
                                    style,
                                    text_value: String::new(),
                                    numeric_value: None,
                                },
                            );
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Text(e)) if in_v || in_is_t => {
                buf.push_str(e.as_ref());
            }
            Ok(Event::GeneralRef(e)) if in_v || in_is_t => {
                if let Some(resolved) = resolve_xml_entity(e.as_ref()) {
                    buf.push_str(&resolved);
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                "v" => in_v = false,
                "t" => in_is_t = false,
                "c" => {
                    if let (Some(rn), Some((_, col_idx))) =
                        (current_row_num, current_cell_ref.take())
                    {
                        let raw_val = buf.trim().to_string();
                        let (text_value, numeric_value) = if current_cell_type == "s" {
                            let idx = raw_val.parse::<usize>().ok();
                            let s = idx
                                .and_then(|i| shared_strings.get(i))
                                .cloned()
                                .unwrap_or_default();
                            let num = s.trim().parse::<u32>().ok();
                            (s, num)
                        } else if current_cell_type == "inlineStr" || current_cell_type == "str" {
                            let num = raw_val.parse::<u32>().ok();
                            (raw_val, num)
                        } else {
                            let num = raw_val
                                .parse::<f64>()
                                .ok()
                                .filter(|f| *f >= 0.0 && f.fract() == 0.0)
                                .map(|f| f as u32);
                            (raw_val, num)
                        };

                        if let Some(pr) = rows.get_mut(&rn) {
                            pr.cells.insert(
                                col_idx,
                                ParsedCell {
                                    style: current_cell_style.take(),
                                    text_value,
                                    numeric_value,
                                },
                            );
                        }
                    }
                    buf.clear();
                    in_v = false;
                    in_is_t = false;
                }
                "row" => current_row_num = None,
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(CoreError::ExcelWrite(e.to_string())),
            _ => {}
        }
    }

    Ok(rows)
}

fn parse_merge_cells(xml: &str) -> Vec<MergeRange> {
    let mut reader = XmlReader::from_str(xml);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e))
                if local_name(e.name().as_ref()) == "mergeCell" =>
            {
                for attr in e.attributes().flatten() {
                    if local_name(attr.key.as_ref()) == "ref" {
                        if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
                            if let Some(mr) = MergeRange::parse(&val) {
                                out.push(mr);
                            }
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn read_shared_strings(zip: &mut ZipArchive<File>) -> Option<Vec<String>> {
    let mut xml = String::new();
    zip.by_name("xl/sharedStrings.xml")
        .ok()?
        .read_to_string(&mut xml)
        .ok()?;

    let mut reader = XmlReader::from_str(&xml);
    let mut strings = Vec::new();
    let mut in_si = false;
    let mut in_t = false;
    let mut current = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "si" => {
                    in_si = true;
                    current.clear();
                }
                "t" if in_si => in_t = true,
                _ => {}
            },
            Ok(Event::Text(e)) if in_t => current.push_str(e.as_ref()),
            Ok(Event::GeneralRef(e)) if in_t => {
                if let Some(resolved) = resolve_xml_entity(e.as_ref()) {
                    current.push_str(&resolved);
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                "t" => in_t = false,
                "si" => {
                    in_si = false;
                    strings.push(std::mem::take(&mut current));
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    Some(strings)
}

fn resolve_xml_entity(name: &str) -> Option<String> {
    match name {
        "amp" => Some("&".to_string()),
        "lt" => Some("<".to_string()),
        "gt" => Some(">".to_string()),
        "quot" => Some("\"".to_string()),
        "apos" => Some("'".to_string()),
        _ if name.starts_with("#x") || name.starts_with("#X") => {
            u32::from_str_radix(&name[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        }
        _ if name.starts_with('#') => name[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        _ => None,
    }
}

fn resolve_sheet_xml_path(zip: &mut ZipArchive<File>, sheet_name: &str) -> Option<String> {
    let mut wb_xml = String::new();
    zip.by_name("xl/workbook.xml")
        .ok()?
        .read_to_string(&mut wb_xml)
        .ok()?;
    let mut reader = XmlReader::from_str(&wb_xml);
    let mut target_rid = None;

    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e))
                if local_name(e.name().as_ref()) == "sheet" =>
            {
                let mut name = None;
                let mut rid = None;
                for attr in e.attributes().flatten() {
                    let key = local_name(attr.key.as_ref());
                    let val = attr
                        .normalized_value(XmlVersion::Explicit1_0)
                        .ok()?
                        .into_owned();
                    if key == "name" {
                        name = Some(val);
                    } else if key == "id" {
                        rid = Some(val);
                    }
                }
                if name.as_deref() == Some(sheet_name) {
                    target_rid = rid;
                    break;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    let rid = target_rid?;
    let mut rels_xml = String::new();
    zip.by_name("xl/_rels/workbook.xml.rels")
        .ok()?
        .read_to_string(&mut rels_xml)
        .ok()?;
    let mut reader = XmlReader::from_str(&rels_xml);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e))
                if local_name(e.name().as_ref()) == "Relationship" =>
            {
                let mut id = None;
                let mut target = None;
                for attr in e.attributes().flatten() {
                    let key = local_name(attr.key.as_ref());
                    let val = attr
                        .normalized_value(XmlVersion::Explicit1_0)
                        .ok()?
                        .into_owned();
                    if key == "Id" {
                        id = Some(val);
                    } else if key == "Target" {
                        target = Some(val);
                    }
                }
                if id.as_deref() == Some(rid.as_str()) {
                    let target = target?;
                    let normalized = target.trim_start_matches('/');
                    return Some(if normalized.starts_with("xl/") {
                        normalized.to_string()
                    } else {
                        format!("xl/{normalized}")
                    });
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

/// 1-based `(row, col)` parser for A1 cell refs (e.g. `"B8"` -> `(8, 2)`).
fn parse_a1(a1: &str) -> Option<(u32, u32)> {
    let bytes = a1.as_bytes();
    let split = bytes.iter().position(|b| b.is_ascii_digit())?;
    if split == 0 {
        return None;
    }
    let mut col: u32 = 0;
    for &b in &bytes[..split] {
        if !b.is_ascii_alphabetic() {
            return None;
        }
        let digit = (b.to_ascii_uppercase() - b'A') as u32 + 1;
        col = col.checked_mul(26)?.checked_add(digit)?;
    }
    let row: u32 = a1[split..].parse().ok()?;
    if row == 0 || col == 0 {
        return None;
    }
    Some((row, col))
}

fn col_to_letters(mut col: u32) -> String {
    let mut chars = Vec::new();
    while col > 0 {
        let rem = ((col - 1) % 26) as u8;
        chars.push((b'A' + rem) as char);
        col = (col - 1) / 26;
    }
    chars.into_iter().rev().collect()
}

fn local_name(name: &str) -> &str {
    match name.rfind(':') {
        Some(pos) => &name[pos + 1..],
        None => name,
    }
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn build_workbook_xml(sheet_name: &str) -> String {
    let escaped = xml_escape(sheet_name);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="{escaped}" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#
    )
}

fn build_new_register_sheet_xml(sheet_name: &str, rows: &[NewRow]) -> String {
    let mut sheet_rows = String::new();
    let title = format!("PUSAT DATA ADMINISTRASI - {}", sheet_name.to_uppercase());
    sheet_rows.push_str(&format!(
        r#"<row r="1">{}</row>"#,
        inline_str_cell("B", 1, Some("1"), &title)
    ));
    sheet_rows.push_str(&format!(
        r#"<row r="4">{}{}</row>"#,
        inline_str_cell("A", 4, Some("1"), "Bulan"),
        inline_str_cell("B", 4, Some("1"), "DAFTAR SURAT")
    ));
    sheet_rows.push_str(&format!(
        r#"<row r="5">{}{}{}{}{}{}</row>"#,
        inline_str_cell("B", 5, Some("1"), "Tanggal"),
        inline_str_cell("C", 5, Some("1"), "No"),
        inline_str_cell("D", 5, Some("1"), "Jenis Surat"),
        inline_str_cell("E", 5, Some("1"), "Nama Kegiatan"),
        inline_str_cell("F", 5, Some("1"), "Pengirim"),
        inline_str_cell("G", 5, Some("1"), "File Surat")
    ));

    let mut merges = vec![
        "B1:G1".to_string(),
        "A4:A5".to_string(),
        "B4:G4".to_string(),
    ];

    // Sort/group chronologically by parsed date or month so interleaved months stay grouped cleanly.
    let mut ordered: Vec<(usize, &NewRow)> = rows.iter().enumerate().collect();
    ordered.sort_by(|(ia, a), (ib, b)| {
        let da = parse_date_str(&a.tanggal_masuk_text);
        let db = parse_date_str(&b.tanggal_masuk_text);
        match (da, db) {
            (Some(x), Some(y)) => x.cmp(&y).then_with(|| ia.cmp(ib)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => {
                let ma = parse_indonesian_month(&a.bulan).unwrap_or(99);
                let mb = parse_indonesian_month(&b.bulan).unwrap_or(99);
                ma.cmp(&mb).then_with(|| ia.cmp(ib))
            }
        }
    });

    let std_map = WriteColMap {
        bulan: Some(1),
        tanggal: Some(2),
        no: Some(3),
        jenis: Some(4),
        nama_kegiatan: Some(5),
        pengirim: Some(6),
        file_surat: Some(7),
    };
    let plain_styles: HashMap<u32, String> = (1..=7).map(|c| (c, "2".to_string())).collect();

    let mut current_row_num: u32 = 6;
    let mut month_counters: HashMap<String, u32> = HashMap::new();
    let mut active_month: Option<(String, u32, u32)> = None;

    for (_, r) in ordered {
        let key = r.bulan.trim().to_uppercase();
        let entry_no = month_counters.entry(key.clone()).or_insert(0);
        *entry_no += 1;
        let no_val = *entry_no;

        let write_month_label = match &mut active_month {
            Some((m, _start, end)) if *m == key => {
                *end = current_row_num;
                None
            }
            Some((_, start, end)) => {
                if *end > *start {
                    merges.push(format!("A{start}:A{end}"));
                }
                active_month = Some((key.clone(), current_row_num, current_row_num));
                Some(r.bulan.as_str())
            }
            None => {
                active_month = Some((key.clone(), current_row_num, current_row_num));
                Some(r.bulan.as_str())
            }
        };

        let cells_map = build_dynamic_cells_map(
            current_row_num,
            &std_map,
            write_month_label,
            no_val,
            r,
            &plain_styles,
        );
        let cells: String = cells_map.into_values().collect();
        sheet_rows.push_str(&format!(r#"<row r="{current_row_num}">{cells}</row>"#));
        current_row_num += 1;
    }

    if let Some((_, start, end)) = active_month {
        if end > start {
            merges.push(format!("A{start}:A{end}"));
        }
    }

    let merge_xml: String = merges
        .iter()
        .map(|m| format!(r#"<mergeCell ref="{m}"/>"#))
        .collect();

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <cols>
    <col min="1" max="1" width="10" customWidth="1"/>
    <col min="2" max="2" width="14" customWidth="1"/>
    <col min="3" max="3" width="6" customWidth="1"/>
    <col min="4" max="4" width="18" customWidth="1"/>
    <col min="5" max="5" width="38" customWidth="1"/>
    <col min="6" max="6" width="22" customWidth="1"/>
    <col min="7" max="7" width="36" customWidth="1"/>
  </cols>
  <sheetData>{sheet_rows}</sheetData>
  <mergeCells count="{}">{merge_xml}</mergeCells>
</worksheet>"#,
        merges.len()
    )
}

const CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

const WORKBOOK_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

const MINIMAL_STYLES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="2">
    <font><sz val="11"/><name val="Calibri"/></font>
    <font><b/><sz val="11"/><name val="Calibri"/></font>
  </fonts>
  <fills count="2">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
  </fills>
  <borders count="2">
    <border><left/><right/><top/><bottom/><diagonal/></border>
    <border>
      <left style="thin"><color auto="1"/></left>
      <right style="thin"><color auto="1"/></right>
      <top style="thin"><color auto="1"/></top>
      <bottom style="thin"><color auto="1"/></bottom>
      <diagonal/>
    </border>
  </borders>
  <cellStyleXfs count="1">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>
  </cellStyleXfs>
  <cellXfs count="3">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
    <xf numFmtId="0" fontId="1" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1" applyAlignment="1"><alignment vertical="center" wrapText="1"/></xf>
  </cellXfs>
</styleSheet>"#;
