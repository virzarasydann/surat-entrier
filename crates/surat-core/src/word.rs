//! Word `.docx` recap table generator matching the HMD TEP FIP UM 2026 screenshot structure.
//!
//! Assumed visual defaults (not measurable from screenshot alone; to be replaced if an original
//! `.docx` template is later supplied):
//! - Page: A4 Landscape (`16838 x 11906` dxa / 297mm x 210mm)
//! - Margins: `720` dxa (0.5 in) all sides -> usable width `15398` dxa
//! - Font: `Times New Roman`, 10 pt (`size = 20` half-points)
//! - Column widths (dxa, sum = 15398):
//!   NO=650, INSTANSI=1850, NO SURAT=2550, HAL=1500, TANGGAL MASUK=1550,
//!   TANGGAL KEGIATAN=1700, ACARA=3648, KEPADA=1950
//! - Shading: Header row `#E6E6E6`, Month banner `#F2F2F2`
//! - Pagination: Fixed table layout + explicit grid + `cant_split` on rows so long ACARA wraps
//!   and 100+ rows paginate cleanly without clipping or dropping rows.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::Path;

use chrono::{Datelike, NaiveDate};
use docx_rs::{
    AlignmentType, Docx, PageMargin, PageOrientationType, Paragraph, Run, RunFonts, Shading,
    ShdType, Table, TableAlignmentType, TableCell, TableCellMargins, TableLayoutType, TableRow,
    VAlignType, WidthType,
};

use crate::linking::{indonesian_month_banner, parse_date_str, parse_indonesian_month};
use crate::model::{CoreError, ExportRow, Result};

const PAGE_WIDTH_DXA: u32 = 16_838;
const PAGE_HEIGHT_DXA: u32 = 11_906;
const MARGIN_DXA: i32 = 720;
const FONT_NAME: &str = "Times New Roman";
const FONT_SIZE_HALF_PT: usize = 20;

const HEADERS: [&str; 8] = [
    "NO",
    "INSTANSI",
    "NO SURAT",
    "HAL",
    "TANGGAL MASUK",
    "TANGGAL KEGIATAN",
    "ACARA",
    "KEPADA",
];

const COL_WIDTHS: [usize; 8] = [650, 1850, 2550, 1500, 1550, 1700, 3648, 1950];
const TOTAL_TABLE_WIDTH: usize = 15_398;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum MonthGroupKey {
    Dated { year: i32, month: u32 },
    Undated { label: String },
}

impl MonthGroupKey {
    fn banner_label(&self) -> String {
        match self {
            MonthGroupKey::Dated { month, .. } => indonesian_month_banner(*month)
                .unwrap_or("LAINNYA")
                .to_string(),
            MonthGroupKey::Undated { label } => {
                if label.trim().is_empty() {
                    "LAINNYA".to_string()
                } else {
                    label.trim().to_uppercase()
                }
            }
        }
    }
}

pub fn build_recap_docx(rows: &[ExportRow], out_path: &Path) -> Result<()> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let grouped = group_and_sort_rows(rows);

    let mut table_rows: Vec<TableRow> = Vec::new();
    table_rows.push(build_header_row());

    for (key, group_rows) in grouped {
        table_rows.push(build_month_banner_row(&key.banner_label()));
        for (idx, row) in group_rows.into_iter().enumerate() {
            let seq_no = idx + 1;
            table_rows.push(build_data_row(seq_no, row));
        }
    }

    let table = Table::new(table_rows)
        .set_grid(COL_WIDTHS.to_vec())
        .width(TOTAL_TABLE_WIDTH, WidthType::Dxa)
        .layout(TableLayoutType::Fixed)
        .align(TableAlignmentType::Center)
        .margins(TableCellMargins::new().margin(80, 100, 80, 100));

    let docx = Docx::new()
        .page_size(PAGE_WIDTH_DXA, PAGE_HEIGHT_DXA)
        .page_orient(PageOrientationType::Landscape)
        .page_margin(
            PageMargin::new()
                .top(MARGIN_DXA)
                .bottom(MARGIN_DXA)
                .left(MARGIN_DXA)
                .right(MARGIN_DXA),
        )
        .add_table(table);

    let file = File::create(out_path)?;
    docx.build()
        .pack(file)
        .map_err(|e| CoreError::DocxWrite(e.to_string()))?;

    Ok(())
}

fn group_and_sort_rows<'a>(rows: &'a [ExportRow]) -> BTreeMap<MonthGroupKey, Vec<&'a ExportRow>> {
    let mut keyed: Vec<(Option<NaiveDate>, usize, &'a ExportRow)> = rows
        .iter()
        .enumerate()
        .map(|(orig_idx, r)| (parse_date_str(&r.tanggal_masuk), orig_idx, r))
        .collect();

    keyed.sort_by(|a, b| match (a.0, b.0) {
        (Some(da), Some(db)) => da.cmp(&db).then_with(|| a.1.cmp(&b.1)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.1.cmp(&b.1),
    });

    let mut groups: BTreeMap<MonthGroupKey, Vec<&'a ExportRow>> = BTreeMap::new();
    for (parsed_date, _orig_idx, row) in keyed {
        let key = if let Some(d) = parsed_date {
            MonthGroupKey::Dated {
                year: d.year(),
                month: d.month(),
            }
        } else if let Some(m) = parse_indonesian_month(&row.bulan) {
            MonthGroupKey::Dated {
                year: 9999,
                month: m,
            }
        } else {
            MonthGroupKey::Undated {
                label: row.bulan.clone(),
            }
        };
        groups.entry(key).or_default().push(row);
    }

    groups
}

fn styled_run(text: &str, bold: bool) -> Run {
    let mut run = Run::new()
        .add_text(text)
        .size(FONT_SIZE_HALF_PT)
        .fonts(
            RunFonts::new()
                .ascii(FONT_NAME)
                .hi_ansi(FONT_NAME)
                .cs(FONT_NAME),
        );
    if bold {
        run = run.bold();
    }
    run
}

fn build_header_row() -> TableRow {
    let cells: Vec<TableCell> = HEADERS
        .iter()
        .zip(COL_WIDTHS.iter())
        .map(|(title, &width)| {
            TableCell::new()
                .width(width, WidthType::Dxa)
                .vertical_align(VAlignType::Center)
                .shading(Shading::new().shd_type(ShdType::Clear).fill("E6E6E6"))
                .add_paragraph(
                    Paragraph::new()
                        .align(AlignmentType::Center)
                        .add_run(styled_run(title, true)),
                )
        })
        .collect();
    TableRow::new(cells).cant_split()
}

fn build_month_banner_row(month_label: &str) -> TableRow {
    let banner_cell = TableCell::new()
        .grid_span(8)
        .width(TOTAL_TABLE_WIDTH, WidthType::Dxa)
        .vertical_align(VAlignType::Center)
        .shading(Shading::new().shd_type(ShdType::Clear).fill("F2F2F2"))
        .add_paragraph(
            Paragraph::new()
                .align(AlignmentType::Center)
                .add_run(styled_run(month_label, true)),
        );
    TableRow::new(vec![banner_cell]).cant_split()
}

fn build_data_row(seq_no: usize, row: &ExportRow) -> TableRow {
    let tanggal_masuk = parse_date_str(&row.tanggal_masuk)
        .map(|d| d.format("%d/%m/%Y").to_string())
        .unwrap_or_else(|| row.tanggal_masuk.trim().to_string());

    let no_str = seq_no.to_string();
    let values: [(&str, AlignmentType); 8] = [
        (&no_str, AlignmentType::Center),
        (row.instansi.trim(), AlignmentType::Left),
        (row.no_surat.trim(), AlignmentType::Left),
        (row.hal.trim(), AlignmentType::Center),
        (&tanggal_masuk, AlignmentType::Center),
        (row.tanggal_kegiatan.trim(), AlignmentType::Left),
        (row.acara.trim(), AlignmentType::Left),
        (row.kepada.trim(), AlignmentType::Left),
    ];

    let cells: Vec<TableCell> = values
        .into_iter()
        .zip(COL_WIDTHS.iter())
        .map(|((val, align), &width)| {
            let mut cell = TableCell::new()
                .width(width, WidthType::Dxa)
                .vertical_align(VAlignType::Center);
            let lines: Vec<&str> = val
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            if lines.is_empty() {
                cell = cell.add_paragraph(
                    Paragraph::new()
                        .align(align)
                        .add_run(styled_run("", false)),
                );
            } else {
                for line in lines {
                    cell = cell.add_paragraph(
                        Paragraph::new()
                            .align(align)
                            .add_run(styled_run(line, false)),
                    );
                }
            }
            cell
        })
        .collect();

    TableRow::new(cells).cant_split()
}
