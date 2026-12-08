use crate::error::AppResult;
use crate::models::{AppConfig, StorageStats};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

pub struct StorageLayout {
    pub root: PathBuf,
    pub database_dir: PathBuf,
    pub db_path: PathBuf,
    pub projects_dir: PathBuf,
    pub templates_dir: PathBuf,
    pub config_path: PathBuf,
}

impl StorageLayout {
    pub fn resolve() -> AppResult<Self> {
        let base = dirs::data_local_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let root = base.join("SnapTest");
        let database_dir = root.join("database");
        let db_path = database_dir.join("snaptest.db");
        let projects_dir = root.join("projects");
        let templates_dir = root.join("templates");
        let config_path = root.join("config.json");

        fs::create_dir_all(&database_dir)?;
        fs::create_dir_all(&projects_dir)?;
        fs::create_dir_all(&templates_dir)?;

        Ok(Self {
            root,
            database_dir,
            db_path,
            projects_dir,
            templates_dir,
            config_path,
        })
    }

    pub fn load_config(&self) -> AppConfig {
        if let Ok(content) = fs::read_to_string(&self.config_path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
                return cfg;
            }
        }
        let default_cfg = AppConfig::default();
        let _ = self.save_config(&default_cfg);
        default_cfg
    }

    pub fn save_config(&self, config: &AppConfig) -> AppResult<()> {
        let json = serde_json::to_string_pretty(config)?;
        let tmp_path = self.config_path.with_extension("json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, &self.config_path)?;
        Ok(())
    }

    pub fn session_dirs(
        &self,
        project_name: &str,
        environment: &str,
        session_name: &str,
        session_id: &str,
    ) -> AppResult<SessionPaths> {
        let proj_slug = slugify(project_name, "default-project");
        let env_slug = slugify(environment, "QA");
        let short_id = &session_id[..session_id.len().min(6)];
        let sess_slug = format!("{}-{}", slugify(session_name, "session"), short_id);

        let session_root = self.projects_dir.join(proj_slug).join(env_slug).join(sess_slug);
        let screenshots_dir = session_root.join("screenshots");
        let thumbs_dir = screenshots_dir.join("thumbnails");
        let reports_dir = session_root.join("reports");

        fs::create_dir_all(&thumbs_dir)?;
        fs::create_dir_all(&reports_dir)?;

        Ok(SessionPaths {
            session_root,
            screenshots_dir,
            thumbs_dir,
            reports_dir,
        })
    }

    pub fn storage_stats(&self) -> StorageStats {
        let total_bytes_used = dir_size(&self.root);
        let available_disk_bytes = available_space_for_path(&self.root);
        // Warn below 500 MB free space
        let low_disk_warning = available_disk_bytes > 0 && available_disk_bytes < 500 * 1024 * 1024;

        StorageStats {
            data_dir: self.root.to_string_lossy().to_string(),
            total_bytes_used,
            available_disk_bytes,
            low_disk_warning,
        }
    }
}

pub struct SessionPaths {
    pub session_root: PathBuf,
    pub screenshots_dir: PathBuf,
    pub thumbs_dir: PathBuf,
    pub reports_dir: PathBuf,
}

pub fn slugify(input: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_dash = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    total = total.saturating_add(dir_size(&p));
                } else {
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }
    total
}

fn available_space_for_path(path: &Path) -> u64 {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return 0;
    };
    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut best_match_len = 0usize;
    let mut best_available = 0u64;

    for disk in &disks {
        let mount = disk.mount_point();
        if canon.starts_with(mount) {
            let len = mount.as_os_str().len();
            if len >= best_match_len {
                best_match_len = len;
                best_available = disk.available_space();
            }
        }
    }
    best_available
}
