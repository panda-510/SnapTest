use std::path::Path;
use windows::core::HSTRING;
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::{FileAccessMode, StorageFile};

pub fn recognize_text(image_path: &Path) -> Option<String> {
    let abs = std::fs::canonicalize(image_path).ok()?;
    let path_str = abs.to_string_lossy();
    // Strip Windows UNC verbatim prefix if present so StorageFile accepts it
    let clean_path = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);

    let h_path = HSTRING::from(clean_path);
    let file = StorageFile::GetFileFromPathAsync(&h_path).ok()?.get().ok()?;
    let stream = file.OpenAsync(FileAccessMode::Read).ok()?.get().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
    let bitmap = decoder.GetSoftwareBitmapAsync().ok()?.get().ok()?;

    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
    let lines = result.Lines().ok()?;

    let mut out = Vec::new();
    let count = lines.Size().ok()?;
    for i in 0..count {
        if let Ok(line) = lines.GetAt(i) {
            if let Ok(text) = line.Text() {
                let s = text.to_string_lossy().trim().to_string();
                if !s.is_empty() {
                    out.push(s);
                }
            }
        }
    }

    if out.is_empty() {
        None
    } else {
        Some(out.join("\n"))
    }
}
