use crate::config::slugify;
use crate::error::{AppError, AppResult};
use crate::models::{
    CreateSessionInput, ExportHistoryItem, ScreenshotItem, ScreenshotStatus, SessionInfo,
    TestCase, UpdateScreenshotInput,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use uuid::Uuid;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            ",
        )?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> AppResult<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                slug TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                slug TEXT NOT NULL,
                environment TEXT NOT NULL,
                tester_name TEXT NOT NULL DEFAULT '',
                build_version TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'active',
                next_seq INTEGER NOT NULL DEFAULT 1,
                storage_dir TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS test_cases (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                code TEXT NOT NULL,
                name TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'Unmarked',
                sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS screenshots (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                test_case_id TEXT REFERENCES test_cases(id) ON DELETE SET NULL,
                seq_number INTEGER NOT NULL,
                screenshot_uid TEXT NOT NULL,
                file_path TEXT NOT NULL,
                thumbnail_path TEXT NOT NULL,
                width INTEGER NOT NULL DEFAULT 0,
                height INTEGER NOT NULL DEFAULT 0,
                capture_mode TEXT NOT NULL DEFAULT 'full_screen',
                monitor_name TEXT NOT NULL DEFAULT '',
                description TEXT NOT NULL DEFAULT '',
                expected_result TEXT NOT NULL DEFAULT '',
                actual_result TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'Unmarked',
                sort_order INTEGER NOT NULL,
                captured_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_screenshots_session_order
                ON screenshots(session_id, sort_order);

            CREATE INDEX IF NOT EXISTS idx_test_cases_session_order
                ON test_cases(session_id, sort_order);

            CREATE TABLE IF NOT EXISTS preferences (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS export_history (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                file_path TEXT NOT NULL,
                screenshot_count INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );
            ",
        )?;

        self.ensure_column("screenshots", "app_name", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("screenshots", "browser_url", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column(
            "screenshots",
            "suggested_description",
            "TEXT NOT NULL DEFAULT ''",
        )?;
        self.ensure_column("screenshots", "ocr_status", "TEXT NOT NULL DEFAULT 'skipped'")?;
        self.ensure_column("screenshots", "image_hash", "TEXT NOT NULL DEFAULT ''")?;
        self.ensure_column("screenshots", "duplicate_of_uid", "TEXT")?;

        Ok(())
    }

    fn ensure_column(&self, table: &str, col_name: &str, col_def: &str) -> AppResult<()> {
        let mut stmt = self
            .conn
            .prepare(&format!("PRAGMA table_info({})", table))?;
        let existing_cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        if !existing_cols.iter().any(|c| c == col_name) {
            self.conn.execute_batch(&format!(
                "ALTER TABLE {} ADD COLUMN {} {};",
                table, col_name, col_def
            ))?;
        }
        Ok(())
    }

    pub fn create_session(
        &mut self,
        input: &CreateSessionInput,
        session_id: &str,
        storage_dir: &str,
    ) -> AppResult<SessionInfo> {
        let now = Utc::now().to_rfc3339();
        let project_name = if input.project_name.trim().is_empty() {
            "Default Project".to_string()
        } else {
            input.project_name.trim().to_string()
        };
        let session_name = if input.session_name.trim().is_empty() {
            format!("Session {}", chrono::Local::now().format("%Y-%m-%d %H:%M"))
        } else {
            input.session_name.trim().to_string()
        };
        let environment = if input.environment.trim().is_empty() {
            "QA".to_string()
        } else {
            input.environment.trim().to_string()
        };
        let tester_name = input
            .tester_name
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_string();
        let build_version = input
            .build_version
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_string();

        let proj_slug = slugify(&project_name, "default-project").to_lowercase();
        let sess_slug = slugify(&session_name, "session").to_lowercase();

        let tx = self.conn.transaction()?;

        let existing_proj: Option<String> = tx
            .query_row(
                "SELECT id FROM projects WHERE slug = ?1",
                params![proj_slug],
                |r| r.get(0),
            )
            .optional()?;

        let project_id = match existing_proj {
            Some(pid) => {
                tx.execute(
                    "UPDATE projects SET name = ?1, updated_at = ?2 WHERE id = ?3",
                    params![project_name, now, pid],
                )?;
                pid
            }
            None => {
                let pid = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO projects (id, name, slug, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![pid, project_name, proj_slug, now, now],
                )?;
                pid
            }
        };

        tx.execute(
            "INSERT INTO sessions (id, project_id, name, slug, environment, tester_name, build_version, status, next_seq, storage_dir, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'active', 1, ?8, ?9, ?10)",
            params![
                session_id,
                project_id,
                session_name,
                sess_slug,
                environment,
                tester_name,
                build_version,
                storage_dir,
                now,
                now
            ],
        )?;

        tx.commit()?;

        self.get_session(session_id)?
            .ok_or_else(|| AppError::NotFound("Created session missing".into()))
    }

    pub fn get_session(&self, session_id: &str) -> AppResult<Option<SessionInfo>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                s.id, s.project_id, p.name, s.name, s.environment, s.tester_name,
                s.build_version, s.status, s.next_seq,
                (SELECT COUNT(*) FROM screenshots sc WHERE sc.session_id = s.id) AS screenshot_count,
                s.storage_dir, s.created_at, s.updated_at
            FROM sessions s
            JOIN projects p ON p.id = s.project_id
            WHERE s.id = ?1
            ",
        )?;

        let row = stmt
            .query_row(params![session_id], |r| {
                Ok(SessionInfo {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    project_name: r.get(2)?,
                    name: r.get(3)?,
                    environment: r.get(4)?,
                    tester_name: r.get(5)?,
                    build_version: r.get(6)?,
                    status: r.get(7)?,
                    next_seq: r.get(8)?,
                    screenshot_count: r.get(9)?,
                    storage_dir: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .optional()?;

        Ok(row)
    }

    pub fn list_sessions(&self, limit: usize) -> AppResult<Vec<SessionInfo>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                s.id, s.project_id, p.name, s.name, s.environment, s.tester_name,
                s.build_version, s.status, s.next_seq,
                (SELECT COUNT(*) FROM screenshots sc WHERE sc.session_id = s.id) AS screenshot_count,
                s.storage_dir, s.created_at, s.updated_at
            FROM sessions s
            JOIN projects p ON p.id = s.project_id
            ORDER BY s.updated_at DESC
            LIMIT ?1
            ",
        )?;

        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(SessionInfo {
                id: r.get(0)?,
                project_id: r.get(1)?,
                project_name: r.get(2)?,
                name: r.get(3)?,
                environment: r.get(4)?,
                tester_name: r.get(5)?,
                build_version: r.get(6)?,
                status: r.get(7)?,
                next_seq: r.get(8)?,
                screenshot_count: r.get(9)?,
                storage_dir: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn set_session_status(&mut self, session_id: &str, status: &str) -> AppResult<SessionInfo> {
        let now = Utc::now().to_rfc3339();
        let affected = self.conn.execute(
            "UPDATE sessions SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![status, now, session_id],
        )?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Session {}", session_id)));
        }
        self.get_session(session_id)?
            .ok_or_else(|| AppError::NotFound(format!("Session {}", session_id)))
    }

    pub fn allocate_next_seq(&mut self, session_id: &str) -> AppResult<i64> {
        let tx = self.conn.transaction()?;
        let next_seq: i64 = tx
            .query_row(
                "SELECT next_seq FROM sessions WHERE id = ?1",
                params![session_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Session {}", session_id)))?;

        let now = Utc::now().to_rfc3339();
        tx.execute(
            "UPDATE sessions SET next_seq = ?1, updated_at = ?2 WHERE id = ?3",
            params![next_seq + 1, now, session_id],
        )?;
        tx.commit()?;
        Ok(next_seq)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_screenshot(
        &mut self,
        id: &str,
        session_id: &str,
        test_case_id: Option<&str>,
        seq_number: i64,
        screenshot_uid: &str,
        file_path: &str,
        thumbnail_path: &str,
        width: u32,
        height: u32,
        capture_mode: &str,
        monitor_name: &str,
        app_name: &str,
        browser_url: &str,
        ocr_status: &str,
        image_hash: &str,
        duplicate_of_uid: Option<&str>,
        captured_at: &str,
    ) -> AppResult<ScreenshotItem> {
        let max_order: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) FROM screenshots WHERE session_id = ?1",
            params![session_id],
            |r| r.get(0),
        )?;

        let valid_tc_id: Option<String> = match test_case_id {
            Some(tc_id) if !tc_id.is_empty() => self
                .conn
                .query_row(
                    "SELECT id FROM test_cases WHERE id = ?1 AND session_id = ?2",
                    params![tc_id, session_id],
                    |r| r.get(0),
                )
                .optional()?,
            _ => None,
        };

        self.conn.execute(
            "INSERT INTO screenshots (
                id, session_id, test_case_id, seq_number, screenshot_uid,
                file_path, thumbnail_path, width, height, capture_mode, monitor_name,
                app_name, browser_url, description, suggested_description, ocr_status,
                image_hash, duplicate_of_uid, expected_result, actual_result, status,
                sort_order, captured_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '', '', ?14, ?15, ?16, '', '', 'Not Tested', ?17, ?18, ?18)",
            params![
                id,
                session_id,
                valid_tc_id,
                seq_number,
                screenshot_uid,
                file_path,
                thumbnail_path,
                width as i64,
                height as i64,
                capture_mode,
                monitor_name,
                app_name,
                browser_url,
                ocr_status,
                image_hash,
                duplicate_of_uid,
                max_order + 1,
                captured_at
            ],
        )?;

        self.conn.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![captured_at, session_id],
        )?;

        self.get_screenshot(id)?
            .ok_or_else(|| AppError::NotFound("Inserted screenshot missing".into()))
    }

    pub fn update_screenshot_ocr(
        &mut self,
        id: &str,
        suggested_description: &str,
        ocr_status: &str,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE screenshots SET suggested_description = ?1, ocr_status = ?2, updated_at = ?3 WHERE id = ?4",
            params![suggested_description, ocr_status, now, id],
        )?;
        Ok(())
    }

    pub fn find_recent_duplicate_uid(
        &self,
        session_id: &str,
        image_hash: &str,
    ) -> AppResult<Option<String>> {
        if image_hash.is_empty() {
            return Ok(None);
        }
        let target_bits = u64::from_str_radix(image_hash, 16).ok();
        let mut stmt = self.conn.prepare(
            "SELECT screenshot_uid, image_hash FROM screenshots
             WHERE session_id = ?1 AND image_hash != ''
             ORDER BY seq_number DESC LIMIT 25",
        )?;
        let rows = stmt.query_map(params![session_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (uid, existing_hash) = row?;
            if existing_hash == image_hash {
                return Ok(Some(uid));
            }
            if let (Some(a), Ok(b)) = (target_bits, u64::from_str_radix(&existing_hash, 16)) {
                // Hamming distance <= 2 bits on 64-bit dHash indicates near-identical screen
                if (a ^ b).count_ones() <= 2 {
                    return Ok(Some(uid));
                }
            }
        }
        Ok(None)
    }

    pub fn get_screenshot(&self, id: &str) -> AppResult<Option<ScreenshotItem>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                sc.id, sc.session_id, sc.test_case_id, tc.code, tc.name,
                sc.seq_number, sc.screenshot_uid, sc.file_path, sc.thumbnail_path,
                sc.width, sc.height, sc.capture_mode, sc.monitor_name,
                sc.app_name, sc.browser_url, sc.description, sc.suggested_description,
                sc.ocr_status, sc.image_hash, sc.duplicate_of_uid,
                sc.expected_result, sc.actual_result,
                sc.status, sc.sort_order, sc.captured_at, sc.updated_at
            FROM screenshots sc
            LEFT JOIN test_cases tc ON tc.id = sc.test_case_id
            WHERE sc.id = ?1
            ",
        )?;

        let item = stmt
            .query_row(params![id], Self::map_screenshot_row)
            .optional()?;
        Ok(item)
    }

    pub fn list_screenshots(&self, session_id: &str) -> AppResult<Vec<ScreenshotItem>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                sc.id, sc.session_id, sc.test_case_id, tc.code, tc.name,
                sc.seq_number, sc.screenshot_uid, sc.file_path, sc.thumbnail_path,
                sc.width, sc.height, sc.capture_mode, sc.monitor_name,
                sc.app_name, sc.browser_url, sc.description, sc.suggested_description,
                sc.ocr_status, sc.image_hash, sc.duplicate_of_uid,
                sc.expected_result, sc.actual_result,
                sc.status, sc.sort_order, sc.captured_at, sc.updated_at
            FROM screenshots sc
            LEFT JOIN test_cases tc ON tc.id = sc.test_case_id
            WHERE sc.session_id = ?1
            ORDER BY sc.sort_order ASC, sc.seq_number ASC
            ",
        )?;

        let rows = stmt.query_map(params![session_id], Self::map_screenshot_row)?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        Ok(items)
    }

    fn map_screenshot_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ScreenshotItem> {
        let status_str: String = r.get(22)?;
        Ok(ScreenshotItem {
            id: r.get(0)?,
            session_id: r.get(1)?,
            test_case_id: r.get(2)?,
            test_case_code: r.get(3)?,
            test_case_name: r.get(4)?,
            seq_number: r.get(5)?,
            screenshot_uid: r.get(6)?,
            file_path: r.get(7)?,
            thumbnail_path: r.get(8)?,
            width: r.get::<_, i64>(9)?.max(0) as u32,
            height: r.get::<_, i64>(10)?.max(0) as u32,
            capture_mode: r.get(11)?,
            monitor_name: r.get(12)?,
            app_name: r.get(13)?,
            browser_url: r.get(14)?,
            description: r.get(15)?,
            suggested_description: r.get(16)?,
            ocr_status: r.get(17)?,
            image_hash: r.get(18)?,
            duplicate_of_uid: r.get(19)?,
            expected_result: r.get(20)?,
            actual_result: r.get(21)?,
            status: ScreenshotStatus::from_str(&status_str),
            sort_order: r.get(23)?,
            captured_at: r.get(24)?,
            updated_at: r.get(25)?,
        })
    }

    pub fn update_screenshot(&mut self, input: &UpdateScreenshotInput) -> AppResult<ScreenshotItem> {
        let existing = self
            .get_screenshot(&input.id)?
            .ok_or_else(|| AppError::NotFound(format!("Screenshot {}", input.id)))?;

        let now = Utc::now().to_rfc3339();
        let description = input
            .description
            .as_deref()
            .unwrap_or(&existing.description);
        let expected_result = input
            .expected_result
            .as_deref()
            .unwrap_or(&existing.expected_result);
        let actual_result = input
            .actual_result
            .as_deref()
            .unwrap_or(&existing.actual_result);
        let status = input
            .status
            .as_ref()
            .unwrap_or(&existing.status)
            .as_str();
        let test_case_id: Option<String> = match &input.test_case_id {
            Some(opt) => opt.clone(),
            None => existing.test_case_id.clone(),
        };

        self.conn.execute(
            "UPDATE screenshots
             SET description = ?1, expected_result = ?2, actual_result = ?3,
                 status = ?4, test_case_id = ?5, updated_at = ?6
             WHERE id = ?7",
            params![
                description,
                expected_result,
                actual_result,
                status,
                test_case_id,
                now,
                input.id
            ],
        )?;

        self.conn.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![now, existing.session_id],
        )?;

        self.get_screenshot(&input.id)?
            .ok_or_else(|| AppError::NotFound(format!("Screenshot {}", input.id)))
    }

    pub fn bulk_update_screenshots(
        &mut self,
        ids: &[String],
        status: Option<ScreenshotStatus>,
        test_case_id: Option<Option<String>>,
    ) -> AppResult<usize> {
        if ids.is_empty() {
            return Ok(0);
        }
        let now = Utc::now().to_rfc3339();
        let tx = self.conn.transaction()?;
        let mut updated = 0usize;

        for id in ids {
            if let Some(ref st) = status {
                updated += tx.execute(
                    "UPDATE screenshots SET status = ?1, updated_at = ?2 WHERE id = ?3",
                    params![st.as_str(), now, id],
                )?;
            }
            if let Some(ref tc) = test_case_id {
                updated += tx.execute(
                    "UPDATE screenshots SET test_case_id = ?1, updated_at = ?2 WHERE id = ?3",
                    params![tc, now, id],
                )?;
            }
        }
        tx.commit()?;
        Ok(updated)
    }

    pub fn reorder_screenshots(&mut self, session_id: &str, ordered_ids: &[String]) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let tx = self.conn.transaction()?;
        for (idx, id) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE screenshots SET sort_order = ?1, updated_at = ?2 WHERE id = ?3 AND session_id = ?4",
                params![(idx + 1) as i64, now, id, session_id],
            )?;
        }
        tx.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![now, session_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_last_screenshot(&self, session_id: &str) -> AppResult<Option<ScreenshotItem>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                sc.id, sc.session_id, sc.test_case_id, tc.code, tc.name,
                sc.seq_number, sc.screenshot_uid, sc.file_path, sc.thumbnail_path,
                sc.width, sc.height, sc.capture_mode, sc.monitor_name,
                sc.app_name, sc.browser_url, sc.description, sc.suggested_description,
                sc.ocr_status, sc.image_hash, sc.duplicate_of_uid,
                sc.expected_result, sc.actual_result,
                sc.status, sc.sort_order, sc.captured_at, sc.updated_at
            FROM screenshots sc
            LEFT JOIN test_cases tc ON tc.id = sc.test_case_id
            WHERE sc.session_id = ?1
            ORDER BY sc.seq_number DESC
            LIMIT 1
            ",
        )?;

        let item = stmt
            .query_row(params![session_id], Self::map_screenshot_row)
            .optional()?;
        Ok(item)
    }

    pub fn delete_screenshots(&mut self, ids: &[String]) -> AppResult<Vec<(String, String)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let tx = self.conn.transaction()?;
        let mut removed_paths = Vec::new();
        let mut touched_sessions = Vec::new();

        for id in ids {
            let row: Option<(String, String, String)> = tx
                .query_row(
                    "SELECT session_id, file_path, thumbnail_path FROM screenshots WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;

            if let Some((session_id, fp, tp)) = row {
                tx.execute("DELETE FROM screenshots WHERE id = ?1", params![id])?;
                removed_paths.push((fp, tp));
                touched_sessions.push(session_id);
            }
        }

        let now = Utc::now().to_rfc3339();
        for sid in touched_sessions {
            tx.execute(
                "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
                params![now, sid],
            )?;
        }
        tx.commit()?;
        Ok(removed_paths)
    }

    pub fn create_test_case(&mut self, session_id: &str, name: &str) -> AppResult<TestCase> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("Test case name cannot be empty".into()));
        }

        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM test_cases WHERE session_id = ?1",
            params![session_id],
            |r| r.get(0),
        )?;
        let max_order: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) FROM test_cases WHERE session_id = ?1",
            params![session_id],
            |r| r.get(0),
        )?;

        // Find next unique TC-XXX code number
        let mut next_num = count + 1;
        loop {
            let candidate = format!("TC-{:03}", next_num);
            let exists: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM test_cases WHERE session_id = ?1 AND code = ?2",
                params![session_id, candidate],
                |r| r.get(0),
            )?;
            if exists == 0 {
                let id = Uuid::new_v4().to_string();
                let now = Utc::now().to_rfc3339();
                self.conn.execute(
                    "INSERT INTO test_cases (id, session_id, code, name, status, sort_order, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 'Unmarked', ?5, ?6, ?6)",
                    params![id, session_id, candidate, trimmed, max_order + 1, now],
                )?;
                return self
                    .get_test_case(&id)?
                    .ok_or_else(|| AppError::NotFound("Created test case missing".into()));
            }
            next_num += 1;
        }
    }

    pub fn get_test_case(&self, id: &str) -> AppResult<Option<TestCase>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                tc.id, tc.session_id, tc.code, tc.name, tc.status, tc.sort_order,
                (SELECT COUNT(*) FROM screenshots sc WHERE sc.test_case_id = tc.id) AS screenshot_count,
                tc.created_at, tc.updated_at
            FROM test_cases tc
            WHERE tc.id = ?1
            ",
        )?;

        let row = stmt
            .query_row(params![id], |r| {
                let st: String = r.get(4)?;
                Ok(TestCase {
                    id: r.get(0)?,
                    session_id: r.get(1)?,
                    code: r.get(2)?,
                    name: r.get(3)?,
                    status: ScreenshotStatus::from_str(&st),
                    sort_order: r.get(5)?,
                    screenshot_count: r.get(6)?,
                    created_at: r.get(7)?,
                    updated_at: r.get(8)?,
                })
            })
            .optional()?;
        Ok(row)
    }

    pub fn list_test_cases(&self, session_id: &str) -> AppResult<Vec<TestCase>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT
                tc.id, tc.session_id, tc.code, tc.name, tc.status, tc.sort_order,
                (SELECT COUNT(*) FROM screenshots sc WHERE sc.test_case_id = tc.id) AS screenshot_count,
                tc.created_at, tc.updated_at
            FROM test_cases tc
            WHERE tc.session_id = ?1
            ORDER BY tc.sort_order ASC, tc.code ASC
            ",
        )?;

        let rows = stmt.query_map(params![session_id], |r| {
            let st: String = r.get(4)?;
            Ok(TestCase {
                id: r.get(0)?,
                session_id: r.get(1)?,
                code: r.get(2)?,
                name: r.get(3)?,
                status: ScreenshotStatus::from_str(&st),
                sort_order: r.get(5)?,
                screenshot_count: r.get(6)?,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn update_test_case(
        &mut self,
        id: &str,
        name: Option<String>,
        status: Option<ScreenshotStatus>,
    ) -> AppResult<TestCase> {
        let existing = self
            .get_test_case(id)?
            .ok_or_else(|| AppError::NotFound(format!("Test case {}", id)))?;

        let new_name = match name {
            Some(n) => {
                let t = n.trim().to_string();
                if t.is_empty() {
                    return Err(AppError::InvalidInput("Test case name cannot be empty".into()));
                }
                t
            }
            None => existing.name,
        };
        let new_status = status.unwrap_or(existing.status);
        let now = Utc::now().to_rfc3339();

        self.conn.execute(
            "UPDATE test_cases SET name = ?1, status = ?2, updated_at = ?3 WHERE id = ?4",
            params![new_name, new_status.as_str(), now, id],
        )?;

        self.get_test_case(id)?
            .ok_or_else(|| AppError::NotFound(format!("Test case {}", id)))
    }

    pub fn reorder_test_cases(&mut self, session_id: &str, ordered_ids: &[String]) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let tx = self.conn.transaction()?;
        for (idx, id) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE test_cases SET sort_order = ?1, updated_at = ?2 WHERE id = ?3 AND session_id = ?4",
                params![(idx + 1) as i64, now, id, session_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_test_case(&mut self, id: &str) -> AppResult<()> {
        let affected = self
            .conn
            .execute("DELETE FROM test_cases WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Test case {}", id)));
        }
        Ok(())
    }

    pub fn record_export(
        &mut self,
        session_id: &str,
        file_path: &str,
        screenshot_count: usize,
    ) -> AppResult<ExportHistoryItem> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO export_history (id, session_id, file_path, screenshot_count, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, session_id, file_path, screenshot_count as i64, now],
        )?;
        Ok(ExportHistoryItem {
            id,
            session_id: session_id.to_string(),
            file_path: file_path.to_string(),
            screenshot_count: screenshot_count as i64,
            created_at: now,
        })
    }

    pub fn list_export_history(&self, session_id: &str) -> AppResult<Vec<ExportHistoryItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, file_path, screenshot_count, created_at
             FROM export_history
             WHERE session_id = ?1
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![session_id], |r| {
            Ok(ExportHistoryItem {
                id: r.get(0)?,
                session_id: r.get(1)?,
                file_path: r.get(2)?,
                screenshot_count: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }
}
