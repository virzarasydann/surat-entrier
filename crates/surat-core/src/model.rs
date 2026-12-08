use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Excel read error: {0}")]
    ExcelRead(String),
    #[error("Excel write error: {0}")]
    ExcelWrite(String),
    #[error("Sheet not found: {0}")]
    SheetNotFound(String),
    #[error("PDF extraction error: {0}")]
    Pdf(String),
    #[error("DOCX read error: {0}")]
    DocxRead(String),
    #[error("DOCX write error: {0}")]
    DocxWrite(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub month_label: Option<String>,
    pub tanggal_masuk_text: String,
    pub tanggal_ambiguous: bool,
    pub no: Option<u32>,
    pub jenis: String,
    pub nama_kegiatan: String,
    pub pengirim: String,
    pub file_surat: String,
    pub raw: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Jenis {
    Known(String),
    Unknown(String),
}

impl Jenis {
    pub fn as_str(&self) -> &str {
        match self {
            Jenis::Known(s) | Jenis::Unknown(s) => s.as_str(),
        }
    }

    pub fn is_known(&self) -> bool {
        matches!(self, Jenis::Known(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    pub source_filename: Option<String>,
    pub nomor: Option<String>,
    pub hal: Option<String>,
    pub jenis: Jenis,
    pub tanggal_surat: Option<String>,
    pub tanggal_kegiatan: Option<String>,
    pub acara: Option<String>,
    pub kepada: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkConfidence {
    Filename,
    Fuzzy,
    Manual,
    NewRow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub row_index: usize,
    pub letter_index: usize,
    pub confidence: LinkConfidence,
}

/// Row structure for appending into an Excel register sheet (SURAT MASUK).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewRow {
    pub bulan: String,
    pub tanggal_masuk_text: String,
    pub jenis: String,
    pub nama_kegiatan: String,
    pub pengirim: String,
    pub file_surat: String,
}

/// Row structure for generating the 8-column Word recap table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportRow {
    pub no: Option<u32>,
    pub instansi: String,
    pub no_surat: String,
    pub hal: String,
    pub tanggal_masuk: String,
    pub tanggal_kegiatan: String,
    pub acara: String,
    pub kepada: String,
    pub bulan: String,
}
