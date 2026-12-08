use std::fs::File;
use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use zip::ZipArchive;

use crate::letter::parse_letter_text;
use crate::model::{CoreError, Letter, Result};

/// Extracts text from a `.docx` file's `word/document.xml` in document order.
/// Paragraphs outside tables emit one line each; cells within a table row `<w:tr>`
/// are joined on the same line so 3-column `Key | : | Value` letter blocks stay parseable.
pub fn extract_docx_text(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    let mut zip = ZipArchive::new(file).map_err(|e| CoreError::DocxRead(e.to_string()))?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .map_err(|e| CoreError::DocxRead(format!("word/document.xml missing: {e}")))?
        .read_to_string(&mut xml)?;

    extract_document_xml_text(&xml)
}

pub fn parse_docx_letter(path: &Path) -> Result<Letter> {
    let text = extract_docx_text(path)?;
    let mut letter = parse_letter_text(&text);
    letter.source_filename = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned());
    Ok(letter)
}

fn extract_document_xml_text(xml: &str) -> Result<String> {
    let mut reader = XmlReader::from_str(xml);

    let mut lines: Vec<String> = Vec::new();
    let mut in_text = false;
    let mut in_para = false;
    let mut current_para = String::new();

    let mut row_depth: usize = 0;
    let mut current_row_cells: Vec<Vec<String>> = Vec::new();
    let mut current_cell_paras: Vec<String> = Vec::new();
    let mut in_cell = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_name(e.name().as_ref()) {
                "tr" => {
                    row_depth += 1;
                    if row_depth == 1 {
                        current_row_cells.clear();
                    }
                }
                "tc" if row_depth == 1 => {
                    in_cell = true;
                    current_cell_paras.clear();
                }
                "p" => {
                    in_para = true;
                    current_para.clear();
                }
                "t" if in_para => {
                    in_text = true;
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => match local_name(e.name().as_ref()) {
                "tab" if in_para => current_para.push(' '),
                "br" | "cr" if in_para => current_para.push('\n'),
                "p" => {
                    if row_depth == 0 {
                        lines.push(String::new());
                    }
                }
                _ => {}
            },
            Ok(Event::Text(e)) if in_text => {
                current_para.push_str(e.as_ref());
            }
            Ok(Event::GeneralRef(e)) if in_text => {
                if let Some(resolved) = resolve_xml_entity(e.as_ref()) {
                    current_para.push_str(&resolved);
                }
            }
            Ok(Event::End(e)) => match local_name(e.name().as_ref()) {
                "t" => in_text = false,
                "p" => {
                    in_para = false;
                    in_text = false;
                    let para = std::mem::take(&mut current_para);
                    if row_depth > 0 && in_cell {
                        for sub in para.lines() {
                            let trimmed = sub.trim();
                            if !trimmed.is_empty() {
                                current_cell_paras.push(trimmed.to_string());
                            }
                        }
                    } else {
                        for sub in para.lines() {
                            lines.push(sub.trim().to_string());
                        }
                    }
                }
                "tc" if row_depth == 1 => {
                    in_cell = false;
                    current_row_cells.push(std::mem::take(&mut current_cell_paras));
                }
                "tr" => {
                    if row_depth == 1 {
                        flush_table_row(&current_row_cells, &mut lines);
                        current_row_cells.clear();
                    }
                    row_depth = row_depth.saturating_sub(1);
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(CoreError::DocxRead(e.to_string())),
            _ => {}
        }
    }

    Ok(lines.join("\n"))
}

fn flush_table_row(cells: &[Vec<String>], lines: &mut Vec<String>) {
    let first_line_parts: Vec<&str> = cells
        .iter()
        .filter_map(|paras| paras.first().map(String::as_str))
        .filter(|s| !s.is_empty())
        .collect();

    if !first_line_parts.is_empty() {
        lines.push(first_line_parts.join(" "));
    }

    // Emit any additional paragraphs inside multi-paragraph cells on following lines.
    for paras in cells {
        for extra in paras.iter().skip(1) {
            if !extra.is_empty() {
                lines.push(extra.clone());
            }
        }
    }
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

fn local_name(name: &str) -> &str {
    match name.rfind(':') {
        Some(pos) => &name[pos + 1..],
        None => name,
    }
}
