use std::collections::HashSet;

/// Generates a concise, readable QA description suggestion from raw OCR lines.
/// Never auto-marks Pass/Fail; strictly produces an editable suggestion string.
pub fn build_smart_suggestion(raw_text: &str) -> Option<String> {
    let lines: Vec<String> = clean_lines(raw_text);
    if lines.is_empty() {
        return None;
    }

    let mut errors: Vec<&str> = Vec::new();
    let mut successes: Vec<&str> = Vec::new();
    let mut warnings: Vec<&str> = Vec::new();
    let mut buttons: Vec<&str> = Vec::new();
    let mut headings: Vec<&str> = Vec::new();

    for line in &lines {
        let lower = line.to_lowercase();
        if is_error_line(&lower) {
            if errors.len() < 2 {
                errors.push(line.as_str());
            }
        } else if is_success_line(&lower) {
            if successes.len() < 2 {
                successes.push(line.as_str());
            }
        } else if is_warning_line(&lower) {
            if warnings.len() < 2 {
                warnings.push(line.as_str());
            }
        } else if is_button_or_cta(&lower, line) {
            if buttons.len() < 3 {
                buttons.push(line.as_str());
            }
        } else if is_heading_candidate(line, &lower) && headings.len() < 2 {
            headings.push(line.as_str());
        }
    }

    let heading = headings
        .first()
        .copied()
        .or_else(|| lines.iter().find(|l| l.len() >= 3 && l.len() <= 48).map(|s| s.as_str()));

    let summary = if !errors.is_empty() {
        let joined_errs = format_quotes(&errors);
        match heading {
            Some(h) if !errors.iter().any(|e| e.eq_ignore_ascii_case(h)) => {
                format!("{} showing error: {}.", trim_punct(h), joined_errs)
            }
            _ => format!("Screen displaying error: {}.", joined_errs),
        }
    } else if !successes.is_empty() {
        let joined_ok = format_quotes(&successes);
        match heading {
            Some(h) if !successes.iter().any(|s| s.eq_ignore_ascii_case(h)) => {
                format!("{} displaying confirmation: {}.", trim_punct(h), joined_ok)
            }
            _ => format!("Confirmation shown: {}.", joined_ok),
        }
    } else if !warnings.is_empty() {
        let joined_warn = format_quotes(&warnings);
        match heading {
            Some(h) if !warnings.iter().any(|w| w.eq_ignore_ascii_case(h)) => {
                format!("{} showing notice: {}.", trim_punct(h), joined_warn)
            }
            _ => format!("Screen showing notice: {}.", joined_warn),
        }
    } else if let Some(h) = heading {
        if !buttons.is_empty() {
            format!("{} screen with {} action.", trim_punct(h), format_quotes(&buttons))
        } else if lines.len() > 1 {
            let second = lines
                .iter()
                .find(|l| !l.eq_ignore_ascii_case(h) && l.len() >= 4)
                .map(|s| s.as_str());
            match second {
                Some(sub) => format!("{} — \"{}\".", trim_punct(h), truncate(sub, 58)),
                None => format!("{} screen.", trim_punct(h)),
            }
        } else {
            format!("{} screen.", trim_punct(h))
        }
    } else {
        let fallback = truncate(&lines[0], 90);
        format!("Visible text: \"{}\".", fallback)
    };

    Some(truncate(&summary, 150))
}

fn clean_lines(raw_text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for raw in raw_text.lines() {
        let line = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_string();

        if line.len() < 3 {
            continue;
        }
        // Skip URL bars, timestamps, single numbers, or browser chrome noise
        if line.chars().all(|c| !c.is_alphabetic()) {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower == "file edit view history bookmarks"
        {
            continue;
        }
        if seen.insert(lower) {
            out.push(line);
        }
        if out.len() >= 40 {
            break;
        }
    }
    out
}

fn is_error_line(lower: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "error",
        "failed",
        "failure",
        "invalid",
        "insufficient",
        "declined",
        "denied",
        "unable to",
        "could not",
        "not found",
        "unauthorized",
        "forbidden",
        "timeout",
        "timed out",
        "exception",
        "required",
        "mismatch",
        "expired",
        "something went wrong",
        "try again",
        "500",
        "404",
        "403",
        "401",
    ];
    KEYWORDS.iter().any(|k| lower.contains(k))
}

fn is_success_line(lower: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "success",
        "successfully",
        "completed",
        "confirmed",
        "saved",
        "created",
        "approved",
        "submitted",
        "verified",
        "thank you",
        "welcome back",
        "payment received",
        "order placed",
        "updated",
    ];
    KEYWORDS.iter().any(|k| lower.contains(k))
}

fn is_warning_line(lower: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "warning",
        "attention",
        "blocked",
        "pending",
        "unavailable",
        "maintenance",
        "locked",
        "limit reached",
        "unsaved",
    ];
    KEYWORDS.iter().any(|k| lower.contains(k))
}

fn is_button_or_cta(lower: &str, orig: &str) -> bool {
    if orig.split_whitespace().count() > 3 || orig.len() > 24 {
        return false;
    }
    const ACTIONS: &[&str] = &[
        "submit",
        "pay now",
        "checkout",
        "sign in",
        "log in",
        "login",
        "sign up",
        "register",
        "continue",
        "save",
        "confirm",
        "cancel",
        "delete",
        "upload",
        "download",
        "export",
        "next",
        "apply",
        "retry",
    ];
    ACTIONS.iter().any(|a| lower == *a || lower.starts_with(&format!("{} ", a)))
}

fn is_heading_candidate(orig: &str, lower: &str) -> bool {
    let words = orig.split_whitespace().count();
    if !(1..=7).contains(&words) || orig.len() > 48 {
        return false;
    }
    if lower.contains("localhost") || lower.contains(".com") {
        return false;
    }
    orig.chars().next().is_some_and(|c| c.is_uppercase())
}

fn format_quotes(items: &[&str]) -> String {
    items
        .iter()
        .map(|s| format!("\"{}\"", truncate(s, 52)))
        .collect::<Vec<_>>()
        .join(" and ")
}

fn trim_punct(s: &str) -> &str {
    s.trim_end_matches(['.', ':', '-', ' '])
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
