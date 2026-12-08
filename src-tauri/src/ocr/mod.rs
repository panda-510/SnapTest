pub mod analyzer;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct OcrOutput {
    pub raw_text: String,
    pub suggested_description: String,
}

/// Runs local offline OCR on a saved screenshot file and builds a smart description suggestion.
/// `engine`: "auto" | "tesseract" | "native"
pub fn analyze_screenshot_ocr(image_path: &Path, engine: &str) -> Option<OcrOutput> {
    if !image_path.exists() {
        return None;
    }

    let raw_text = match engine {
        "tesseract" => run_tesseract_cli(image_path)?,
        "native" => run_native_ocr(image_path)?,
        _ => run_tesseract_cli(image_path).or_else(|| run_native_ocr(image_path))?,
    };

    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return None;
    }

    let suggestion = analyzer::build_smart_suggestion(trimmed)?;
    Some(OcrOutput {
        raw_text: trimmed.to_string(),
        suggested_description: suggestion,
    })
}

fn run_native_ocr(image_path: &Path) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        macos::recognize_text(image_path)
    }
    #[cfg(target_os = "windows")]
    {
        windows::recognize_text(image_path)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = image_path;
        None
    }
}

fn run_tesseract_cli(image_path: &Path) -> Option<String> {
    let candidates = [
        "tesseract",
        "/opt/homebrew/bin/tesseract",
        "/usr/local/bin/tesseract",
        r"C:\Program Files\Tesseract-OCR\tesseract.exe",
        r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe",
    ];

    for bin in candidates {
        let output = Command::new(bin)
            .arg(image_path)
            .arg("stdout")
            .arg("--psm")
            .arg("6")
            .output();

        if let Ok(out) = output {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }
    None
}
