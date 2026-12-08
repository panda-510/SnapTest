use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;

extern "C" {
    fn snaptest_macos_ocr_file(image_path: *const c_char) -> *mut c_char;
    fn snaptest_macos_ocr_free(ptr: *mut c_char);
}

pub fn recognize_text(image_path: &Path) -> Option<String> {
    let path_str = image_path.to_str()?;
    let c_path = CString::new(path_str).ok()?;

    unsafe {
        let raw_ptr = snaptest_macos_ocr_file(c_path.as_ptr());
        if raw_ptr.is_null() {
            return None;
        }
        let result = CStr::from_ptr(raw_ptr).to_string_lossy().into_owned();
        snaptest_macos_ocr_free(raw_ptr);
        let trimmed = result.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }
}
