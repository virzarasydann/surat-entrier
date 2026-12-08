use std::fs;
use std::path::Path;
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

use crate::model::{CoreError, Result};

#[derive(Debug, Clone)]
pub struct RenderedPage {
    pub width: u32,
    pub height: u32,
    /// Straight (unpremultiplied) RGBA8 pixels, length `width * height * 4`.
    pub rgba: Vec<u8>,
}

pub fn pdf_page_count(path: &Path) -> Result<usize> {
    let bytes = Arc::new(fs::read(path)?);
    let pdf = Pdf::new(bytes).map_err(|e| CoreError::Pdf(format!("{e:?}")))?;
    Ok(pdf.pages().len())
}

pub fn render_pdf_page(path: &Path, page: usize, scale: f32) -> Result<RenderedPage> {
    let clamped_scale = scale.clamp(0.25, 4.0);
    let bytes = Arc::new(fs::read(path)?);
    let pdf = Pdf::new(bytes).map_err(|e| CoreError::Pdf(format!("{e:?}")))?;
    let pages = pdf.pages();
    let pdf_page = pages.get(page).ok_or_else(|| {
        CoreError::Pdf(format!(
            "page index {page} out of range (document has {} pages)",
            pages.len()
        ))
    })?;

    let cache = RenderCache::new();
    let interpreter_settings = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: clamped_scale,
        y_scale: clamped_scale,
        bg_color: WHITE,
    };

    let pixmap = hayro::render(
        pdf_page,
        &cache,
        &interpreter_settings,
        &render_settings,
        &pixmap_settings,
    );

    let width = u32::from(pixmap.width());
    let height = u32::from(pixmap.height());
    let mut rgba = pixmap.data_as_u8_slice().to_vec();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = f32::from(a) / 255.0;
            px[0] = (f32::from(px[0]) / af).min(255.0) as u8;
            px[1] = (f32::from(px[1]) / af).min(255.0) as u8;
            px[2] = (f32::from(px[2]) / af).min(255.0) as u8;
        }
    }

    Ok(RenderedPage {
        width,
        height,
        rgba,
    })
}
