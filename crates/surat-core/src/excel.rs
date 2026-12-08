use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader};
use chrono::Datelike;
use quick_xml::events::Event;
use quick_xml::{Reader as XmlReader, XmlVersion};
use zip::ZipArchive;

use crate::model::{CoreError, Result, Row, Sheet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateOrder {
    MonthFirst,
    DayFirst,
    Iso,
}

pub fn sheet_names(path: &Path) -> Result<Vec<String>> {
    let wb = open_workbook_auto(path).map_err(|e| CoreError::ExcelRead(e.to_string()))?;
    Ok(wb.sheet_names().to_vec())
}

pub fn read_sheet(path: &Path, sheet_name: &str) -> Result<Sheet> {
    let mut wb = open_workbook_auto(path).map_err(|e| CoreError::ExcelRead(e.to_string()))?;
    if !wb.sheet_names().iter().any(|n| n == sheet_name) {
        return Err(CoreError::SheetNotFound(sheet_name.to_string()));
    }

    let range = wb
        .worksheet_range(sheet_name)
        .map_err(|e| CoreError::ExcelRead(e.to_string()))?;

    let date_orders = load_xlsx_date_orders(path, sheet_name).unwrap_or_default();

    let (end_row, end_col) = match range.end() {
        Some((r, c)) => (r, c),
        None => {
            return Ok(Sheet {
                name: sheet_name.to_string(),
                columns: Vec::new(),
                rows: Vec::new(),
            });
        }
    };

    // Dynamically detect the header row (scans rows 0..=15 so row-1 standard sheets,
    // row-2 titled sheets, and HMD's row 4-5 dual header all work without tight coupling).
    let (header_row, columns) = detect_header_row_and_columns(&range, end_row, end_col);
    if columns.is_empty() {
        return Ok(Sheet {
            name: sheet_name.to_string(),
            columns,
            rows: Vec::new(),
        });
    }

    let col_map = ColumnMap::from_headers(&columns);
    let mut rows = Vec::new();

    for r in (header_row + 1)..=end_row {
        let mut raw = Vec::with_capacity(columns.len());
        let mut has_data = false;

        for c in 0..columns.len() {
            let cell = range.get_value((r, c as u32));
            let text = cell_plain_text(cell, date_orders.get(&(r, c as u32)).copied());
            let is_bulan_col = col_map.bulan == Some(c);
            if !is_bulan_col && !text.is_empty() {
                has_data = true;
            }
            raw.push(text);
        }

        if !has_data {
            continue;
        }

        let month_label = col_map.bulan.and_then(|idx| non_empty(&raw, idx));
        let (tanggal_masuk_text, tanggal_ambiguous) = match col_map.tanggal {
            Some(tc) => read_date_cell(
                range.get_value((r, tc as u32)),
                date_orders.get(&(r, tc as u32)).copied(),
            ),
            None => (String::new(), false),
        };
        let no = col_map
            .no
            .and_then(|nc| parse_u32_cell(range.get_value((r, nc as u32))));
        let jenis = col_map.jenis.map(|idx| get_str(&raw, idx)).unwrap_or_default();
        let nama_kegiatan = col_map
            .nama_kegiatan
            .map(|idx| get_str(&raw, idx))
            .unwrap_or_default();
        let pengirim = col_map
            .pengirim
            .map(|idx| get_str(&raw, idx))
            .unwrap_or_default();
        let file_surat = {
            let primary = col_map
                .file_surat
                .map(|idx| get_str(&raw, idx))
                .unwrap_or_default();
            if primary.is_empty() {
                col_map
                    .file_surat_fallback
                    .map(|idx| get_str(&raw, idx))
                    .unwrap_or_default()
            } else {
                primary
            }
        };

        rows.push(Row {
            month_label,
            tanggal_masuk_text,
            tanggal_ambiguous,
            no,
            jenis,
            nama_kegiatan,
            pengirim,
            file_surat,
            raw,
        });
    }

    Ok(Sheet {
        name: sheet_name.to_string(),
        columns,
        rows,
    })
}

/// Returns true when the detected headers contain at least two recognized letter-register columns
/// (so non-register sheets like `HALAMAN UTAMA` are rejected before writing).
pub fn is_register_sheet(columns: &[String]) -> bool {
    let map = ColumnMap::from_headers(columns);
    let hits = [
        map.tanggal.is_some(),
        map.jenis.is_some(),
        map.nama_kegiatan.is_some(),
        map.pengirim.is_some(),
        map.file_surat.is_some(),
    ]
    .into_iter()
    .filter(|&b| b)
    .count();
    hits >= 2
}

fn header_keyword_score(cells: &[String]) -> usize {
    let mut score = 0usize;
    let mut seen_tgl = false;
    let mut seen_no = false;
    let mut seen_jenis = false;
    let mut seen_keg = false;
    let mut seen_pengirim = false;
    let mut seen_file = false;
    let mut seen_bulan = false;

    for raw in cells {
        let h = raw.trim().to_lowercase();
        if h.is_empty() || h.len() > 40 {
            continue;
        }
        if !seen_bulan && h == "bulan" {
            seen_bulan = true;
            score += 1;
        } else if !seen_tgl && (h.contains("tanggal") || h == "tgl" || h.starts_with("tgl ")) {
            seen_tgl = true;
            score += 2;
        } else if !seen_no && (h == "no" || h == "no." || h == "nomor") {
            seen_no = true;
            score += 1;
        } else if !seen_jenis && (h.contains("jenis") || h == "hal" || h == "perihal") {
            seen_jenis = true;
            score += 2;
        } else if !seen_keg
            && (h.contains("nama kegiatan") || h == "kegiatan" || h == "acara" || h.contains("uraian"))
        {
            seen_keg = true;
            score += 2;
        } else if !seen_pengirim
            && (h.contains("pengirim")
                || h.contains("instansi")
                || h.contains("pengaju")
                || h.contains("asal surat"))
        {
            seen_pengirim = true;
            score += 2;
        } else if !seen_file && (h.contains("file") || h.contains("berkas") || h.contains("lampiran"))
        {
            seen_file = true;
            score += 2;
        }
    }
    score
}

fn detect_header_row_and_columns(
    range: &calamine::Range<Data>,
    end_row: u32,
    end_col: u32,
) -> (u32, Vec<String>) {
    let scan_limit = end_row.min(15);
    let mut best_row: Option<u32> = None;
    let mut best_score = 0usize;
    let mut first_multi_col_row: Option<u32> = None;
    let mut first_non_empty_row: Option<u32> = None;

    for r in 0..=scan_limit {
        let row_vals: Vec<String> = (0..=end_col)
            .map(|c| cell_plain_text(range.get_value((r, c)), None))
            .collect();
        let non_empty_count = row_vals.iter().filter(|s| !s.is_empty()).count();
        if non_empty_count > 0 && first_non_empty_row.is_none() {
            first_non_empty_row = Some(r);
        }
        if non_empty_count >= 2 && first_multi_col_row.is_none() {
            first_multi_col_row = Some(r);
        }
        let score = header_keyword_score(&row_vals);
        if score > best_score {
            best_score = score;
            best_row = Some(r);
        }
    }

    let header_row = if best_score >= 3 {
        best_row.unwrap_or(0)
    } else {
        first_multi_col_row.or(first_non_empty_row).unwrap_or(0)
    };

    let mut columns = Vec::new();
    let mut last_non_empty_col = 0usize;
    let mut any_header = false;
    for c in 0..=end_col {
        let primary = cell_plain_text(range.get_value((header_row, c)), None);
        let merged_above = if primary.is_empty() && header_row > 0 {
            let above = cell_plain_text(range.get_value((header_row - 1, c)), None);
            // Pull parent label for vertically merged headers like `A4:A5 = "Bulan"`,
            // while ignoring long banner titles.
            if !above.is_empty() && above.len() <= 24 {
                above
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let header = if !primary.is_empty() {
            primary
        } else {
            merged_above
        };
        if !header.is_empty() {
            last_non_empty_col = c as usize;
            any_header = true;
        }
        columns.push(header);
    }

    if !any_header {
        return (header_row, Vec::new());
    }
    columns.truncate(last_non_empty_col + 1);
    (header_row, columns)
}

struct ColumnMap {
    bulan: Option<usize>,
    tanggal: Option<usize>,
    no: Option<usize>,
    jenis: Option<usize>,
    nama_kegiatan: Option<usize>,
    pengirim: Option<usize>,
    file_surat: Option<usize>,
    file_surat_fallback: Option<usize>,
}

impl ColumnMap {
    fn from_headers(columns: &[String]) -> Self {
        let lower: Vec<String> = columns.iter().map(|c| c.trim().to_lowercase()).collect();
        let find = |pred: fn(&str) -> bool| lower.iter().position(|h| pred(h));

        let bulan = find(|h| h == "bulan");
        let tanggal = find(|h| h.contains("tanggal") || h == "tgl" || h.starts_with("tgl "));
        let no = find(|h| h == "no" || h == "no." || h == "nomor");
        let jenis = find(|h| h.contains("jenis") || h == "hal" || h == "perihal");
        let nama_kegiatan = find(|h| {
            h.contains("nama kegiatan") || h == "kegiatan" || h == "acara" || h.contains("uraian")
        });
        let pengirim = find(|h| h.contains("pengirim") || h.contains("instansi") || h.contains("asal"))
            .or_else(|| find(|h| h.contains("pengaju")));

        let resmi_file = find(|h| h.contains("resmi") && h.contains("file"));
        let draft_file = find(|h| h.contains("draft") && h.contains("file"));
        let generic_file = find(|h| h.contains("file surat") || h == "file" || h.contains("berkas"));

        let (file_surat, file_surat_fallback) = match (resmi_file, draft_file, generic_file) {
            (Some(r), d, _) => (Some(r), d),
            (None, Some(d), _) => (Some(d), None),
            (None, None, Some(g)) => (Some(g), None),
            (None, None, None) => (None, None),
        };

        Self {
            bulan,
            tanggal,
            no,
            jenis,
            nama_kegiatan,
            pengirim,
            file_surat,
            file_surat_fallback,
        }
    }
}

fn non_empty(raw: &[String], idx: usize) -> Option<String> {
    raw.get(idx)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn get_str(raw: &[String], idx: usize) -> String {
    raw.get(idx).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn read_date_cell(cell: Option<&Data>, order: Option<DateOrder>) -> (String, bool) {
    match cell {
        Some(Data::String(s)) => (s.trim().to_string(), false),
        Some(Data::DateTime(dt)) => {
            if let Some(naive) = dt.as_datetime().map(|d| d.date()) {
                let text = match order {
                    Some(DateOrder::MonthFirst) => naive.format("%m/%d/%Y").to_string(),
                    Some(DateOrder::DayFirst) | None => naive.format("%d/%m/%Y").to_string(),
                    Some(DateOrder::Iso) => naive.format("%Y-%m-%d").to_string(),
                };
                // Stored Excel dates with day <= 12 can reflect MM/DD vs DD/MM locale inversion.
                let ambiguous = naive.day() <= 12;
                (text, ambiguous)
            } else {
                (dt.as_f64().to_string(), true)
            }
        }
        Some(Data::DateTimeIso(s)) => (s.trim().to_string(), false),
        Some(other) => (cell_plain_text(Some(other), order), false),
        None => (String::new(), false),
    }
}

fn parse_u32_cell(cell: Option<&Data>) -> Option<u32> {
    match cell {
        Some(Data::Int(n)) if *n >= 0 => u32::try_from(*n).ok(),
        Some(Data::Float(f)) if *f >= 0.0 && f.fract() == 0.0 => Some(*f as u32),
        Some(Data::String(s)) => s.trim().parse::<u32>().ok(),
        _ => None,
    }
}

fn cell_plain_text(cell: Option<&Data>, order: Option<DateOrder>) -> String {
    match cell {
        None | Some(Data::Empty) => String::new(),
        Some(Data::String(s)) => s.trim().to_string(),
        Some(Data::Int(i)) => i.to_string(),
        Some(Data::Float(f)) => {
            if f.fract() == 0.0 && *f >= i64::MIN as f64 && *f <= i64::MAX as f64 {
                (*f as i64).to_string()
            } else {
                f.to_string()
            }
        }
        Some(Data::Bool(b)) => b.to_string(),
        Some(Data::DateTime(_)) => read_date_cell(cell, order).0,
        Some(Data::DateTimeIso(s)) | Some(Data::DurationIso(s)) => s.trim().to_string(),
        Some(Data::Error(e)) => format!("{e:?}"),
    }
}

/// Inspects an `.xlsx` archive's `styles.xml` and target worksheet XML so each numeric date
/// cell can be formatted using its actual Excel display format (e.g. `mm/dd/yyyy` vs `dd/mm/yyyy`).
fn load_xlsx_date_orders(path: &Path, sheet_name: &str) -> Option<HashMap<(u32, u32), DateOrder>> {
    let file = File::open(path).ok()?;
    let mut zip = ZipArchive::new(file).ok()?;

    let sheet_xml_path = resolve_sheet_xml_path(&mut zip, sheet_name)?;
    let xf_orders = parse_styles_date_orders(&mut zip)?;
    parse_sheet_cell_orders(&mut zip, &sheet_xml_path, &xf_orders)
}

fn read_zip_string(zip: &mut ZipArchive<File>, entry: &str) -> Option<String> {
    let mut buf = String::new();
    zip.by_name(entry).ok()?.read_to_string(&mut buf).ok()?;
    Some(buf)
}

fn resolve_sheet_xml_path(zip: &mut ZipArchive<File>, sheet_name: &str) -> Option<String> {
    let wb_xml = read_zip_string(zip, "xl/workbook.xml")?;
    let mut reader = XmlReader::from_str(&wb_xml);
    let mut target_rid = None;

    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local_name(e.name().as_ref()) == "sheet" => {
                let mut name = None;
                let mut rid = None;
                for attr in e.attributes().flatten() {
                    let key = local_name(attr.key.as_ref());
                    let val = attr.normalized_value(XmlVersion::Explicit1_0).ok()?.into_owned();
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
    let rels_xml = read_zip_string(zip, "xl/_rels/workbook.xml.rels")?;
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
                    let val = attr.normalized_value(XmlVersion::Explicit1_0).ok()?.into_owned();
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

fn parse_styles_date_orders(zip: &mut ZipArchive<File>) -> Option<Vec<Option<DateOrder>>> {
    let styles_xml = read_zip_string(zip, "xl/styles.xml")?;
    let mut reader = XmlReader::from_str(&styles_xml);

    let mut custom_fmts: HashMap<u32, String> = HashMap::new();
    let mut xf_orders: Vec<Option<DateOrder>> = Vec::new();
    let mut in_cell_xfs = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "cellXfs" => in_cell_xfs = true,
                "numFmt" => record_num_fmt(&e, &mut custom_fmts),
                "xf" if in_cell_xfs => xf_orders.push(xf_date_order(&e, &custom_fmts)),
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                "numFmt" => record_num_fmt(&e, &mut custom_fmts),
                "xf" if in_cell_xfs => xf_orders.push(xf_date_order(&e, &custom_fmts)),
                _ => {}
            },
            Ok(Event::End(e)) if local_name(e.name().as_ref()) == "cellXfs" => {
                in_cell_xfs = false;
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    Some(xf_orders)
}

fn record_num_fmt(e: &quick_xml::events::BytesStart<'_>, out: &mut HashMap<u32, String>) {
    let mut id = None;
    let mut code = None;
    for attr in e.attributes().flatten() {
        let key = local_name(attr.key.as_ref());
        if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
            if key == "numFmtId" {
                id = val.parse::<u32>().ok();
            } else if key == "formatCode" {
                code = Some(val.into_owned());
            }
        }
    }
    if let (Some(id), Some(code)) = (id, code) {
        out.insert(id, code);
    }
}

fn xf_date_order(
    e: &quick_xml::events::BytesStart<'_>,
    custom_fmts: &HashMap<u32, String>,
) -> Option<DateOrder> {
    let mut num_fmt_id = None;
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == "numFmtId" {
            num_fmt_id = attr.normalized_value(XmlVersion::Explicit1_0).ok()?.parse::<u32>().ok();
        }
    }
    let id = num_fmt_id?;
    if let Some(code) = custom_fmts.get(&id) {
        return classify_date_format(code);
    }
    match id {
        14 | 22 => Some(DateOrder::MonthFirst),
        15..=17 => Some(DateOrder::DayFirst),
        _ => None,
    }
}

fn classify_date_format(code: &str) -> Option<DateOrder> {
    // Strip bracketed locale/color directives `[...]` and quoted string literals `"..."`.
    let mut cleaned = String::with_capacity(code.len());
    let mut in_bracket = false;
    let mut in_quote = false;
    let mut escaped = false;
    for ch in code.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        if ch == '[' {
            in_bracket = true;
            continue;
        }
        if ch == ']' {
            in_bracket = false;
            continue;
        }
        if !in_bracket {
            cleaned.push(ch.to_ascii_lowercase());
        }
    }

    let first_section = cleaned.split(';').next().unwrap_or("");
    let pos_d = first_section.find('d');
    let pos_m = first_section.find('m');
    let pos_y = first_section.find('y');

    match (pos_y, pos_m, pos_d) {
        (Some(y), Some(m), Some(d)) if y < m && m < d => Some(DateOrder::Iso),
        (_, Some(m), Some(d)) if m < d => Some(DateOrder::MonthFirst),
        (_, Some(m), Some(d)) if d < m => Some(DateOrder::DayFirst),
        _ => None,
    }
}

fn parse_sheet_cell_orders(
    zip: &mut ZipArchive<File>,
    sheet_xml_path: &str,
    xf_orders: &[Option<DateOrder>],
) -> Option<HashMap<(u32, u32), DateOrder>> {
    let xml = read_zip_string(zip, sheet_xml_path)?;
    let mut reader = XmlReader::from_str(&xml);
    let mut map = HashMap::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if local_name(e.name().as_ref()) == "c" => {
                let mut cell_ref = None;
                let mut style_idx = None;
                for attr in e.attributes().flatten() {
                    let key = local_name(attr.key.as_ref());
                    if let Ok(val) = attr.normalized_value(XmlVersion::Explicit1_0) {
                        if key == "r" {
                            cell_ref = parse_a1_ref(&val);
                        } else if key == "s" {
                            style_idx = val.parse::<usize>().ok();
                        }
                    }
                }
                if let (Some(coord), Some(s)) = (cell_ref, style_idx) {
                    if let Some(Some(order)) = xf_orders.get(s) {
                        map.insert(coord, *order);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    Some(map)
}

fn parse_a1_ref(a1: &str) -> Option<(u32, u32)> {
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
    let row_1based: u32 = a1[split..].parse().ok()?;
    if row_1based == 0 || col == 0 {
        return None;
    }
    Some((row_1based - 1, col - 1))
}

fn local_name(name: &str) -> &str {
    match name.rfind(':') {
        Some(pos) => &name[pos + 1..],
        None => name,
    }
}
