//! Text extraction for the `moltis-pdf-preview` helper only.
//!
//! The gateway must not call this in-process. `pdf-extract` panics on some
//! statement fonts, and release builds abort, which drops the Telegram update.

use std::path::Path;

pub fn extract_pdf_text_at_path(path: &Path) -> Result<String, ()> {
    pdf_extract::extract_text(path).map_err(|_| ())
}
