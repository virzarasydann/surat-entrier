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

use crate::linking::parse_indonesian_month;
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
/// 1. Creates a timestamped backup `<stem>.bak-<timestamp>.xlsx` beside the original.
/// 2. Modifies only the target worksheet XML (untouched sheets, drawings, styles, and
///    sharedStrings are raw-copied byte-for-byte).
/// 3. Writes to a temporary file in the same directory and atomically renames over `path`.
pub fn append_row(path: &Path, sheet_name: &str, row: &NewRow) -> Result<()> {
    if !path.exists() {
        return Err(CoreError::ExcelWrite(format!(
            "workbook does not exist: {}",
            path.display()
        )));
    }

    let _backup_path = create_backup(path)?;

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

    let updated_sheet_xml = insert_row_into_sheet_xml(&sheet_xml, &shared_strings, row)?;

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

    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Creates a brand-new `.xlsx` register with the same structure as `SURAT MASUK`:
/// title row 1, merged header rows 4–5, columns A..G, data starting at row 6.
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

fn insert_row_into_sheet_xml(
    xml: &str,
    shared_strings: &[String],
    new_row: &NewRow,
) -> Result<String> {
    let parsed_rows = parse_sheet_rows(xml, shared_strings)?;
    let merges = parse_merge_cells(xml);

    let target_month = parse_indonesian_month(&new_row.bulan);
    let target_label_lower = new_row.bulan.trim().to_lowercase();

    // Identify month groups starting at row >= 6 via non-empty col A values.
    let mut month_starts: Vec<(u32, String)> = parsed_rows
        .values()
        .filter(|r| r.row_num >= 6)
        .filter_map(|r| {
            r.cells
                .get(&1)
                .map(|c| c.text_value.trim())
                .filter(|s| !s.is_empty())
                .map(|s| (r.row_num, s.to_string()))
        })
        .collect();
    month_starts.sort_by_key(|(r, _)| *r);

    let max_occupied_row = parsed_rows
        .values()
        .filter(|r| {
            r.row_num >= 6
                && r.cells
                    .iter()
                    .any(|(&col, c)| (1..=7).contains(&col) && !c.text_value.trim().is_empty())
        })
        .map(|r| r.row_num)
        .max()
        .unwrap_or(5);

    let mut groups: Vec<MonthGroup> = Vec::new();
    for (idx, (start_row, label)) in month_starts.iter().enumerate() {
        let merged_end = merges
            .iter()
            .find(|m| m.start_col == 1 && m.end_col == 1 && m.start_row == *start_row)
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
            // Compute next_no from existing numeric No values (col C = 3) in this group.
            let mut max_no: u32 = 0;
            let mut last_data_row: Option<u32> = None;
            for r_num in group.start_row..=group.end_row {
                if let Some(pr) = parsed_rows.get(&r_num) {
                    let has_data = pr
                        .cells
                        .iter()
                        .any(|(&col, c)| (2..=7).contains(&col) && !c.text_value.trim().is_empty());
                    if has_data {
                        last_data_row = Some(r_num);
                        if let Some(n) = pr.cells.get(&3).and_then(|c| c.numeric_value) {
                            max_no = max_no.max(n);
                        }
                    }
                }
            }
            let assigned_no = max_no + 1;

            // Check if there is a free slot already inside the month group's merge block.
            let candidate_slot = match last_data_row {
                None => Some(group.start_row),
                Some(last) if last < group.end_row => Some(last + 1),
                Some(_) => None,
            };

            if let Some(slot_row) = candidate_slot {
                let styles = extract_row_styles(&parsed_rows, slot_row, last_data_row);
                fill_existing_or_new_row_in_xml(
                    xml,
                    slot_row,
                    None,
                    assigned_no,
                    new_row,
                    &styles,
                )
            } else {
                // Group is full: insert a new row directly after group.end_row, shifting rows & merges.
                let insert_at = group.end_row + 1;
                let styles = extract_row_styles(&parsed_rows, group.end_row, Some(group.end_row));
                let shifted = shift_rows_and_merges_down(xml, insert_at, Some(group.start_row))?;
                fill_existing_or_new_row_in_xml(
                    &shifted,
                    insert_at,
                    None,
                    assigned_no,
                    new_row,
                    &styles,
                )
            }
        }
        None => {
            // New month group not present yet: append after the last occupied row.
            let append_at = max_occupied_row + 1;
            let styles = extract_row_styles(&parsed_rows, max_occupied_row, Some(max_occupied_row));
            fill_existing_or_new_row_in_xml(
                xml,
                append_at,
                Some(new_row.bulan.as_str()),
                1,
                new_row,
                &styles,
            )
        }
    }
}

fn extract_row_styles(
    rows: &BTreeMap<u32, ParsedRow>,
    primary_row: u32,
    fallback_row: Option<u32>,
) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    for col in 1..=7 {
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

fn fill_existing_or_new_row_in_xml(
    xml: &str,
    target_row: u32,
    month_label_to_write: Option<&str>,
    no_val: u32,
    new_row: &NewRow,
    styles: &HashMap<u32, String>,
) -> Result<String> {
    let new_cells = build_row_cells_xml(target_row, month_label_to_write, no_val, new_row, styles);

    // Try replacing cells B..G (and A if writing a new month label) inside an existing `<row r="target_row">`.
    if let Some((row_start, row_end, is_self_closing, open_tag)) = find_row_span(xml, target_row) {
        let replacement = if is_self_closing {
            let trimmed_open = open_tag.trim_end_matches("/>");
            format!("{trimmed_open}>{new_cells}</row>")
        } else {
            let inner = &xml[row_start + open_tag.len()..row_end - "</row>".len()];
            let (kept_before, kept_after) =
                split_existing_row_cells(inner, month_label_to_write.is_some());
            format!("{open_tag}{kept_before}{new_cells}{kept_after}</row>")
        };
        let mut out = String::with_capacity(xml.len() + replacement.len());
        out.push_str(&xml[..row_start]);
        out.push_str(&replacement);
        out.push_str(&xml[row_end..]);
        return Ok(out);
    }

    // Row element did not exist: insert `<row r="target_row">...</row>` in sorted row order inside `<sheetData>`.
    let row_xml = format!(r#"<row r="{target_row}">{new_cells}</row>"#);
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

fn build_row_cells_xml(
    row_num: u32,
    month_label: Option<&str>,
    no_val: u32,
    new_row: &NewRow,
    styles: &HashMap<u32, String>,
) -> String {
    let mut out = String::new();
    if let Some(bulan) = month_label {
        out.push_str(&inline_str_cell(
            "A",
            row_num,
            styles.get(&1).map(String::as_str),
            bulan,
        ));
    }
    out.push_str(&inline_str_cell(
        "B",
        row_num,
        styles.get(&2).map(String::as_str),
        &new_row.tanggal_masuk_text,
    ));
    out.push_str(&number_cell(
        "C",
        row_num,
        styles.get(&3).map(String::as_str),
        no_val,
    ));
    out.push_str(&inline_str_cell(
        "D",
        row_num,
        styles.get(&4).map(String::as_str),
        &new_row.jenis,
    ));
    out.push_str(&inline_str_cell(
        "E",
        row_num,
        styles.get(&5).map(String::as_str),
        &new_row.nama_kegiatan,
    ));
    out.push_str(&inline_str_cell(
        "F",
        row_num,
        styles.get(&6).map(String::as_str),
        &new_row.pengirim,
    ));
    out.push_str(&inline_str_cell(
        "G",
        row_num,
        styles.get(&7).map(String::as_str),
        &new_row.file_surat,
    ));
    out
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

/// Splits existing cells inside a `<row>` into columns before B..G (e.g. col A when kept)
/// and columns after G (e.g. col H..M), so emitted cells remain in strict ascending column order.
fn split_existing_row_cells(inner: &str, replace_col_a: bool) -> (String, String) {
    let mut before = String::new();
    let mut after = String::new();
    let mut cursor = 0usize;

    while let Some(rel) = inner[cursor..].find("<c ") {
        let start = cursor + rel;

        let tag_end_rel = match inner[start..].find('>') {
            Some(p) => p,
            None => {
                after.push_str(&inner[start..]);
                return (before, after);
            }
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
        let col_idx = extract_attr(open_tag, "r")
            .and_then(|r| parse_a1(&r))
            .map(|(_, c)| c)
            .unwrap_or(0);

        if col_idx == 1 {
            if !replace_col_a {
                before.push_str(&inner[start..cell_end]);
            }
        } else if col_idx > 7 {
            after.push_str(&inner[start..cell_end]);
        }
        cursor = cell_end;
    }

    (before, after)
}

/// Shifts all `<row r="R">` with `R >= insert_at` down by 1 (updating cell `r` references),
/// and updates `<mergeCells>` ranges accordingly (expanding any column-A merge starting at `expand_group_start`).
fn shift_rows_and_merges_down(
    xml: &str,
    insert_at: u32,
    expand_group_start: Option<u32>,
) -> Result<String> {
    let mut shifted = shift_sheet_data_rows(xml, insert_at);
    shifted = shift_merge_cells(&shifted, insert_at, expand_group_start);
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

    // Replace the row's own r="<old_row>" once, then update all `<c r="<COL><old_row>"` references.
    let mut out = chunk.replacen(&old_r_attr, &new_r_attr, 1);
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
    out = rebuilt;
    out
}

fn shift_merge_cells(xml: &str, insert_at: u32, expand_group_start: Option<u32>) -> String {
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
                if Some(mr.start_row) == expand_group_start
                    && mr.start_col == 1
                    && mr.end_col == 1
                    && mr.end_row + 1 == insert_at
                {
                    mr.end_row += 1;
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
    let mut current_cell_ref: Option<(u32, u32, String)> = None;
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
                                "r" => {
                                    if let Some((r, c)) = parse_a1(&val) {
                                        current_cell_ref = Some((r, c, col_to_letters(c)));
                                    }
                                }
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
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                "v" => in_v = false,
                "t" => in_is_t = false,
                "c" => {
                    if let (Some(rn), Some((_, col_idx, _))) =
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

    // Group rows in order by month, restarting No at 1 per month group.
    let mut current_row_num: u32 = 6;
    let mut month_counters: HashMap<String, u32> = HashMap::new();
    let mut active_month: Option<(String, u32, u32)> = None;
    let plain_styles: HashMap<u32, String> = (1..=7).map(|c| (c, "2".to_string())).collect();

    for r in rows {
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

        let cells = build_row_cells_xml(
            current_row_num,
            write_month_label,
            no_val,
            r,
            &plain_styles,
        );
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
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

const WORKBOOK_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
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
