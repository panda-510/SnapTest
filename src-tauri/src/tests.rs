use crate::capture::{
    check_permission, compute_dhash, crop_region_from_file, list_monitors, save_png_and_thumbnail,
};
use crate::config::slugify;
use crate::db::Database;
use crate::export::xlsx::generate_session_report;
use crate::models::{
    AppConfig, CreateSessionInput, RegionRect, ScreenshotStatus, UpdateScreenshotInput,
};
use crate::ocr::analyzer::build_smart_suggestion;
use image::{Rgba, RgbaImage};
use std::fs;
use uuid::Uuid;

fn temp_test_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("snaptest_test_{}_{}", label, Uuid::new_v4()));
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn test_slugify_sanitization() {
    assert_eq!(slugify("My QA Project!", "fallback"), "My-QA-Project");
    assert_eq!(slugify("   ", "default"), "default");
    assert_eq!(slugify("UAT / v2.1", "QA"), "UAT-v2-1");
}

#[test]
fn test_database_session_screenshots_and_test_cases() {
    let dir = temp_test_dir("db");
    let db_path = dir.join("snaptest.db");
    let mut db = Database::open(&db_path).expect("open sqlite db");

    let session_id = Uuid::new_v4().to_string();
    let session = db
        .create_session(
            &CreateSessionInput {
                project_name: "Checkout Web".into(),
                session_name: "Smoke Run 1".into(),
                environment: "UAT".into(),
                tester_name: Some("Alex".into()),
                build_version: Some("1.4.2".into()),
            },
            &session_id,
            dir.to_str().unwrap(),
        )
        .expect("create session");

    assert_eq!(session.project_name, "Checkout Web");
    assert_eq!(session.environment, "UAT");
    assert_eq!(session.status, "active");

    // Test cases
    let tc1 = db.create_test_case(&session.id, "User Login").unwrap();
    assert_eq!(tc1.code, "TC-001");
    let tc2 = db.create_test_case(&session.id, "Payment").unwrap();
    assert_eq!(tc2.code, "TC-002");

    let seq1 = db.allocate_next_seq(&session.id).unwrap();
    let seq2 = db.allocate_next_seq(&session.id).unwrap();
    assert_eq!(seq1, 1);
    assert_eq!(seq2, 2);

    let sc1 = db
        .insert_screenshot(
            "sc-1",
            &session.id,
            Some(&tc1.id),
            seq1,
            "SS-001",
            "/tmp/1.png",
            "/tmp/1_t.png",
            1920,
            1080,
            "full_screen",
            "Primary",
            "Google Chrome — Checkout",
            "https://example.test/checkout",
            "pending",
            "abcd1234abcd1234",
            None,
            "2026-12-01T10:00:00Z",
        )
        .unwrap();
    let sc2 = db
        .insert_screenshot(
            "sc-2",
            &session.id,
            None,
            seq2,
            "SS-002",
            "/tmp/2.png",
            "/tmp/2_t.png",
            1920,
            1080,
            "active_window",
            "Browser",
            "Firefox — Login",
            "",
            "done",
            "abcd1234abcd1234",
            Some("SS-001"),
            "2026-12-01T10:01:00Z",
        )
        .unwrap();

    assert_eq!(sc1.screenshot_uid, "SS-001");
    assert_eq!(sc1.test_case_code.as_deref(), Some("TC-001"));
    assert_eq!(sc1.status, ScreenshotStatus::NotTested);
    assert_eq!(sc2.screenshot_uid, "SS-002");
    assert_eq!(sc2.duplicate_of_uid.as_deref(), Some("SS-001"));

    // Verify duplicate lookup finds SS-002 / SS-001
    let dup = db
        .find_recent_duplicate_uid(&session.id, "abcd1234abcd1234")
        .unwrap();
    assert!(dup.is_some());

    // Update OCR suggestion without touching user description
    db.update_screenshot_ocr(&sc1.id, "Checkout page showing total.", "done")
        .unwrap();
    let after_ocr = db.get_screenshot(&sc1.id).unwrap().unwrap();
    assert_eq!(after_ocr.suggested_description, "Checkout page showing total.");
    assert_eq!(after_ocr.description, "");

    // Reorder test cases
    db.reorder_test_cases(&session.id, &[tc2.id.clone(), tc1.id.clone()])
        .unwrap();
    let tcs = db.list_test_cases(&session.id).unwrap();
    assert_eq!(tcs[0].id, tc2.id);

    // Update screenshot metadata
    let updated = db
        .update_screenshot(&UpdateScreenshotInput {
            id: sc1.id.clone(),
            description: Some("Login screen renders cleanly".into()),
            expected_result: Some("Login form visible".into()),
            actual_result: Some("Visible and aligned".into()),
            status: Some(ScreenshotStatus::Pass),
            test_case_id: Some(Some(tc1.id.clone())),
        })
        .unwrap();
    assert_eq!(updated.status, ScreenshotStatus::Pass);
    assert_eq!(updated.test_case_code.as_deref(), Some("TC-001"));

    // Reorder screenshots
    db.reorder_screenshots(&session.id, &[sc2.id.clone(), sc1.id.clone()])
        .unwrap();
    let ordered = db.list_screenshots(&session.id).unwrap();
    assert_eq!(ordered[0].id, sc2.id);
    assert_eq!(ordered[1].id, sc1.id);

    // Delete test case preserves screenshots as unassigned
    db.delete_test_case(&tc1.id).unwrap();
    let after_tc_del = db.get_screenshot(&sc1.id).unwrap().unwrap();
    assert!(after_tc_del.test_case_id.is_none());

    // Pause and resume
    let paused = db.set_session_status(&session.id, "paused").unwrap();
    assert_eq!(paused.status, "paused");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_backward_compatible_status_and_config_deserialization() {
    // Legacy "Unmarked" string from older databases maps cleanly to NotTested
    assert_eq!(ScreenshotStatus::from_str("Unmarked"), ScreenshotStatus::NotTested);
    assert_eq!(ScreenshotStatus::from_str("Not Tested"), ScreenshotStatus::NotTested);
    assert_eq!(ScreenshotStatus::NotTested.as_str(), "Not Tested");

    // Partial legacy config JSON deserializes with safe defaults
    let legacy_json = r#"{"theme":"dark","lastEnvironment":"UAT"}"#;
    let parsed: AppConfig = serde_json::from_str(legacy_json).expect("deserialize legacy config");
    assert_eq!(parsed.theme, "dark");
    assert_eq!(parsed.last_environment, "UAT");
    assert!(parsed.post_capture_panel_enabled);
    assert!(parsed.ocr_enabled);
    assert!(parsed.detect_duplicates);
}

#[test]
fn test_ocr_smart_description_analyzer() {
    let err_text = "Payment Checkout\nOrder #1024\nInsufficient balance\nTransaction failed\nRetry";
    let err_suggestion = build_smart_suggestion(err_text).expect("error suggestion");
    assert!(err_suggestion.contains("Payment Checkout"));
    assert!(err_suggestion.contains("Insufficient balance"));
    assert!(err_suggestion.contains("Transaction failed"));

    let ok_text = "Account Settings\nProfile updated successfully\nSave";
    let ok_suggestion = build_smart_suggestion(ok_text).expect("success suggestion");
    assert!(ok_suggestion.contains("Account Settings"));
    assert!(ok_suggestion.contains("Profile updated successfully"));

    assert!(build_smart_suggestion("   \n 123 \n ").is_none());
}

#[test]
fn test_image_save_thumbnail_region_crop_and_xlsx_export() {
    let dir = temp_test_dir("export");
    let db_path = dir.join("snaptest.db");
    let mut db = Database::open(&db_path).expect("open db");

    let session_id = Uuid::new_v4().to_string();
    let session = db
        .create_session(
            &CreateSessionInput {
                project_name: "Billing App".into(),
                session_name: "Regression".into(),
                environment: "QA".into(),
                tester_name: Some("Sam".into()),
                build_version: Some("v3.0.1".into()),
            },
            &session_id,
            dir.to_str().unwrap(),
        )
        .unwrap();

    // Create a synthetic 1200x800 RGBA image
    let mut img = RgbaImage::new(1200, 800);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = Rgba([(x % 255) as u8, (y % 255) as u8, 180, 255]);
    }

    let full_png = dir.join("screenshots").join("001_test.png");
    let thumb_png = dir.join("screenshots").join(".thumbs").join("001_test_thumb.png");
    let (w, h) = save_png_and_thumbnail(&img, &full_png, &thumb_png).unwrap();
    assert_eq!((w, h), (1200, 800));
    assert!(full_png.exists());
    assert!(thumb_png.exists());

    let dhash = compute_dhash(&img);
    assert_eq!(dhash.len(), 16);

    // Verify thumbnail was resized down to <= 440px wide
    let thumb_dims = image::image_dimensions(&thumb_png).unwrap();
    assert_eq!(thumb_dims.0, 440);

    // Verify HiDPI region crop scaling (e.g. viewport 600x400 -> 2x physical 1200x800)
    let cropped = crop_region_from_file(
        &full_png,
        &RegionRect {
            monitor_id: None,
            x: 50,
            y: 50,
            width: 200,
            height: 100,
            viewport_width: 600,
            viewport_height: 400,
        },
    )
    .unwrap();
    assert_eq!(cropped.dimensions(), (400, 200));

    let tc = db.create_test_case(&session.id, "Invoice Export").unwrap();
    let seq = db.allocate_next_seq(&session.id).unwrap();
    let sc = db
        .insert_screenshot(
            "sc-exp-1",
            &session.id,
            Some(&tc.id),
            seq,
            "SS-001",
            full_png.to_str().unwrap(),
            thumb_png.to_str().unwrap(),
            w,
            h,
            "full_screen",
            "Built-in Display",
            "Billing App — Invoices",
            "https://billing.local/invoices",
            "done",
            &dhash,
            None,
            "2026-12-01T12:00:00Z",
        )
        .unwrap();

    db.update_screenshot(&UpdateScreenshotInput {
        id: sc.id.clone(),
        description: Some("Invoice PDF button visible".into()),
        expected_result: Some("Downloads PDF".into()),
        actual_result: Some("Failed with 500".into()),
        status: Some(ScreenshotStatus::Fail),
        test_case_id: Some(Some(tc.id.clone())),
    })
    .unwrap();

    let screenshots = db.list_screenshots(&session.id).unwrap();
    let xlsx_path = dir.join("reports").join("report.xlsx");
    let export_res = generate_session_report(&session, &screenshots, &xlsx_path).unwrap();

    assert_eq!(export_res.screenshot_count, 1);
    assert_eq!(export_res.fail_count, 1);
    assert_eq!(export_res.pass_count, 0);
    assert_eq!(export_res.not_tested_count, 0);
    assert!(xlsx_path.exists());
    assert!(full_png.exists());

    // Inspect generated XLSX zip archive to confirm Summary, Evidence, and embedded PNG image exist
    let file_bytes = fs::read(&xlsx_path).unwrap();
    assert_eq!(&file_bytes[0..2], b"PK");
    let hay = String::from_utf8_lossy(&file_bytes);
    assert!(hay.contains("xl/media/image1.png"), "Expected embedded PNG in XLSX");
    assert!(hay.contains("xl/worksheets/sheet1.xml"));
    assert!(hay.contains("xl/worksheets/sheet2.xml"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_platform_capture_metadata_smoke() {
    let perm = check_permission();
    assert!(!perm.platform.is_empty());
    assert!(!perm.message.is_empty());
    let _ = list_monitors();
}

#[cfg(target_os = "macos")]
#[test]
fn test_live_macos_vision_ocr_on_png() {
    use image::{DynamicImage, ImageFormat, Rgba};

    // Minimal 5x7 bitmap glyphs to synthesize a clean offline test screenshot without external fonts
    fn glyph(ch: char) -> [u8; 7] {
        match ch {
            'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
            'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
            'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
            'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
            'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
            _ => [0; 7],
        }
    }

    let dir = temp_test_dir("ocr_live");
    let png_path = dir.join("ocr_sample.png");
    let mut img = RgbaImage::from_pixel(900, 320, Rgba([255, 255, 255, 255]));
    let text = "PAYMENT FAILED";
    let scale = 6u32;
    let start_x = 60u32;
    let start_y = 120u32;

    for (idx, ch) in text.chars().enumerate() {
        let g = glyph(ch);
        let ox = start_x + (idx as u32) * (6 * scale);
        for (row_idx, bits) in g.iter().enumerate() {
            for col in 0..5u32 {
                if (bits >> (4 - col)) & 1 == 1 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            img.put_pixel(
                                ox + col * scale + dx,
                                start_y + (row_idx as u32) * scale + dy,
                                Rgba([15, 23, 42, 255]),
                            );
                        }
                    }
                }
            }
        }
    }

    DynamicImage::ImageRgba8(img)
        .save_with_format(&png_path, ImageFormat::Png)
        .expect("save sample ocr png");

    let ocr = crate::ocr::analyze_screenshot_ocr(&png_path, "native")
        .expect("Vision OCR should recognize text on crisp sample PNG");
    assert!(
        ocr.raw_text.to_uppercase().contains("PAYMENT")
            || ocr.raw_text.to_uppercase().contains("FAILED"),
        "Unexpected OCR text: {}",
        ocr.raw_text
    );
    assert!(!ocr.suggested_description.is_empty());

    let _ = fs::remove_dir_all(&dir);
}
