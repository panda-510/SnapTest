use crate::error::AppResult;
use crate::models::{ExportResult, ScreenshotItem, ScreenshotStatus, SessionInfo};
use chrono::{DateTime, Local, Utc};
use rust_xlsxwriter::{
    Color, Format, FormatAlign, FormatBorder, Image, ObjectMovement, Workbook, Worksheet,
};
use std::fs;
use std::path::Path;

pub fn generate_session_report(
    session: &SessionInfo,
    screenshots: &[ScreenshotItem],
    output_path: &Path,
) -> AppResult<ExportResult> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut pass_count = 0usize;
    let mut fail_count = 0usize;
    let mut blocked_count = 0usize;
    let mut not_tested_count = 0usize;

    for sc in screenshots {
        match sc.status {
            ScreenshotStatus::Pass => pass_count += 1,
            ScreenshotStatus::Fail => fail_count += 1,
            ScreenshotStatus::Blocked => blocked_count += 1,
            ScreenshotStatus::NotTested => not_tested_count += 1,
        }
    }

    let mut workbook = Workbook::new();
    let export_time_local = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    {
        let summary_ws = workbook.add_worksheet();
        summary_ws.set_name("Summary")?;
        write_summary_sheet(
            summary_ws,
            session,
            screenshots.len(),
            pass_count,
            fail_count,
            blocked_count,
            not_tested_count,
            &export_time_local,
        )?;
    }

    {
        let evidence_ws = workbook.add_worksheet();
        evidence_ws.set_name("Evidence")?;
        write_evidence_sheet(evidence_ws, screenshots)?;
    }

    workbook.save(output_path)?;

    Ok(ExportResult {
        file_path: output_path.to_string_lossy().to_string(),
        screenshot_count: screenshots.len(),
        pass_count,
        fail_count,
        blocked_count,
        not_tested_count,
        created_at: Utc::now().to_rfc3339(),
    })
}

#[allow(clippy::too_many_arguments)]
fn write_summary_sheet(
    ws: &mut Worksheet,
    session: &SessionInfo,
    total: usize,
    pass_count: usize,
    fail_count: usize,
    blocked_count: usize,
    not_tested_count: usize,
    export_date: &str,
) -> AppResult<()> {
    ws.set_column_width(0, 22)?;
    ws.set_column_width(1, 46)?;
    ws.set_column_width(2, 18)?;

    let title_fmt = Format::new()
        .set_bold()
        .set_font_size(16)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1E293B))
        .set_align(FormatAlign::Left)
        .set_align(FormatAlign::VerticalCenter);

    let subtitle_fmt = Format::new()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x475569))
        .set_italic();

    let section_fmt = Format::new()
        .set_bold()
        .set_font_size(11)
        .set_font_color(Color::RGB(0x0F172A))
        .set_background_color(Color::RGB(0xE2E8F0))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::VerticalCenter);

    let label_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x334155))
        .set_background_color(Color::RGB(0xF8FAFC))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::VerticalCenter);

    let value_fmt = Format::new()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x0F172A))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::VerticalCenter);

    let num_fmt = Format::new()
        .set_bold()
        .set_font_size(11)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter);

    ws.set_row_height(0, 34)?;
    ws.merge_range(0, 0, 0, 2, "  SnapTest QA Execution Report", &title_fmt)?;
    ws.set_row_height(1, 20)?;
    ws.write_string_with_format(1, 0, "Generated offline by SnapTest", &subtitle_fmt)?;

    // Session Metadata Table
    ws.set_row_height(3, 24)?;
    ws.merge_range(3, 0, 3, 1, "Session Details", &section_fmt)?;

    let meta_rows = [
        ("Project", session.project_name.as_str()),
        ("Session", session.name.as_str()),
        ("Environment", session.environment.as_str()),
        (
            "Tester",
            if session.tester_name.is_empty() {
                "—"
            } else {
                session.tester_name.as_str()
            },
        ),
        (
            "Build Version",
            if session.build_version.is_empty() {
                "—"
            } else {
                session.build_version.as_str()
            },
        ),
        ("Date", export_date),
    ];

    for (i, (k, v)) in meta_rows.iter().enumerate() {
        let row = (4 + i) as u32;
        ws.set_row_height(row, 22)?;
        ws.write_string_with_format(row, 0, *k, &label_fmt)?;
        ws.write_string_with_format(row, 1, *v, &value_fmt)?;
    }

    // Status Summary Table
    let summary_start = 11u32;
    ws.set_row_height(summary_start, 24)?;
    ws.merge_range(summary_start, 0, summary_start, 1, "Execution Summary", &section_fmt)?;

    let pass_fmt = num_fmt
        .clone()
        .set_background_color(Color::RGB(0xDCFCE7))
        .set_font_color(Color::RGB(0x166534));
    let fail_fmt = num_fmt
        .clone()
        .set_background_color(Color::RGB(0xFEE2E2))
        .set_font_color(Color::RGB(0x991B1B));
    let blocked_fmt = num_fmt
        .clone()
        .set_background_color(Color::RGB(0xFEF3C7))
        .set_font_color(Color::RGB(0x92400E));
    let not_tested_fmt = num_fmt
        .clone()
        .set_background_color(Color::RGB(0xF1F5F9))
        .set_font_color(Color::RGB(0x475569));

    let counts = [
        ("Total Screenshots", total as f64, &num_fmt),
        ("Pass Count", pass_count as f64, &pass_fmt),
        ("Fail Count", fail_count as f64, &fail_fmt),
        ("Blocked Count", blocked_count as f64, &blocked_fmt),
        ("Not Tested Count", not_tested_count as f64, &not_tested_fmt),
    ];

    for (idx, (label, val, fmt)) in counts.iter().enumerate() {
        let r = summary_start + 1 + idx as u32;
        ws.set_row_height(r, 22)?;
        ws.write_string_with_format(r, 0, *label, &label_fmt)?;
        ws.write_number_with_format(r, 1, *val, fmt)?;
    }

    Ok(())
}

fn write_evidence_sheet(ws: &mut Worksheet, screenshots: &[ScreenshotItem]) -> AppResult<()> {
    let headers = [
        "Sequence #",
        "Test Case ID",
        "Test Case Name",
        "Screenshot ID",
        "Description",
        "Expected Result",
        "Actual Result",
        "Status",
        "Screenshot",
        "Timestamp",
        "App / Context",
    ];

    let widths = [12.0, 14.0, 24.0, 15.0, 34.0, 26.0, 26.0, 14.0, 48.0, 22.0, 28.0];
    for (col, w) in widths.iter().enumerate() {
        ws.set_column_width(col as u16, *w)?;
    }

    let header_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1E293B))
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0x334155))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter);

    ws.set_row_height(0, 28)?;
    for (col, h) in headers.iter().enumerate() {
        ws.write_string_with_format(0, col as u16, *h, &header_fmt)?;
    }

    ws.set_freeze_panes(1, 0)?;

    let cell_center = Format::new()
        .set_font_size(10)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::Top)
        .set_text_wrap();

    let cell_left = Format::new()
        .set_font_size(10)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_align(FormatAlign::Left)
        .set_align(FormatAlign::Top)
        .set_text_wrap();

    let pass_fmt = cell_center
        .clone()
        .set_bold()
        .set_background_color(Color::RGB(0xDCFCE7))
        .set_font_color(Color::RGB(0x166534));
    let fail_fmt = cell_center
        .clone()
        .set_bold()
        .set_background_color(Color::RGB(0xFEE2E2))
        .set_font_color(Color::RGB(0x991B1B));
    let blocked_fmt = cell_center
        .clone()
        .set_bold()
        .set_background_color(Color::RGB(0xFEF3C7))
        .set_font_color(Color::RGB(0x92400E));
    let not_tested_fmt = cell_center
        .clone()
        .set_background_color(Color::RGB(0xF1F5F9))
        .set_font_color(Color::RGB(0x475569));

    const MAX_IMG_W_PX: f64 = 320.0;
    const MAX_IMG_H_PX: f64 = 195.0;

    for (idx, sc) in screenshots.iter().enumerate() {
        let row = (idx + 1) as u32;
        let seq_display = (idx + 1) as f64;
        let tc_code = sc.test_case_code.as_deref().unwrap_or("—");
        let tc_name = sc.test_case_name.as_deref().unwrap_or("—");

        ws.write_number_with_format(row, 0, seq_display, &cell_center)?;
        ws.write_string_with_format(row, 1, tc_code, &cell_center)?;
        ws.write_string_with_format(row, 2, tc_name, &cell_left)?;
        ws.write_string_with_format(row, 3, &sc.screenshot_uid, &cell_center)?;
        ws.write_string_with_format(row, 4, &sc.description, &cell_left)?;
        ws.write_string_with_format(row, 5, &sc.expected_result, &cell_left)?;
        ws.write_string_with_format(row, 6, &sc.actual_result, &cell_left)?;

        let status_fmt = match sc.status {
            ScreenshotStatus::Pass => &pass_fmt,
            ScreenshotStatus::Fail => &fail_fmt,
            ScreenshotStatus::Blocked => &blocked_fmt,
            ScreenshotStatus::NotTested => &not_tested_fmt,
        };
        ws.write_string_with_format(row, 7, sc.status.as_str(), status_fmt)?;

        // Bordered blank cell behind embedded image
        ws.write_string_with_format(row, 8, "", &cell_center)?;

        let formatted_ts = format_timestamp(&sc.captured_at);
        ws.write_string_with_format(row, 9, &formatted_ts, &cell_center)?;

        let context = match (sc.app_name.is_empty(), sc.browser_url.is_empty()) {
            (false, false) => format!("{}\n{}", sc.app_name, sc.browser_url),
            (false, true) => sc.app_name.clone(),
            (true, false) => sc.browser_url.clone(),
            (true, true) => sc.monitor_name.clone(),
        };
        ws.write_string_with_format(row, 10, &context, &cell_left)?;

        // Compute minimum row height for wrapped text
        let text_lines = [
            estimate_lines(&sc.description, 32),
            estimate_lines(&sc.expected_result, 24),
            estimate_lines(&sc.actual_result, 24),
            estimate_lines(tc_name, 22),
            estimate_lines(&context, 26),
        ]
        .into_iter()
        .max()
        .unwrap_or(1);
        let mut target_row_height_pt = (text_lines as f64 * 15.0).max(28.0);

        let img_path = Path::new(&sc.file_path);
        if img_path.exists() {
            let img_bytes = fs::read(img_path)?;
            if !img_bytes.is_empty() {
                let mut img = Image::new_from_buffer(&img_bytes)?;
                let raw_w = if sc.width > 0 {
                    sc.width as f64
                } else {
                    img.width().max(1.0)
                };
                let raw_h = if sc.height > 0 {
                    sc.height as f64
                } else {
                    img.height().max(1.0)
                };

                let scale = (MAX_IMG_W_PX / raw_w).min(MAX_IMG_H_PX / raw_h).min(1.0);
                let scaled_h_px = raw_h * scale;

                img = img
                    .set_scale_width(scale)
                    .set_scale_height(scale)
                    .set_object_movement(ObjectMovement::MoveAndSizeWithCells)
                    .set_alt_text(format!("{} screenshot", sc.screenshot_uid));

                let img_row_pt = scaled_h_px * 0.75 + 12.0;
                if img_row_pt > target_row_height_pt {
                    target_row_height_pt = img_row_pt;
                }

                ws.set_row_height(row, target_row_height_pt)?;
                ws.insert_image_with_offset(row, 8, &img, 6, 6)?;
                continue;
            }
        }

        ws.set_row_height(row, target_row_height_pt)?;
    }

    if !screenshots.is_empty() {
        ws.autofilter(0, 0, screenshots.len() as u32, (headers.len() - 1) as u16)?;
    }

    Ok(())
}

fn estimate_lines(text: &str, col_chars: usize) -> usize {
    if text.is_empty() {
        return 1;
    }
    text.lines()
        .map(|line| {
            let len = line.chars().count();
            ((len + col_chars - 1) / col_chars).max(1)
        })
        .sum::<usize>()
        .max(1)
}

fn format_timestamp(iso: &str) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
        let local_dt: DateTime<Local> = dt.with_timezone(&Local);
        return local_dt.format("%Y-%m-%d %H:%M:%S").to_string();
    }
    iso.to_string()
}
