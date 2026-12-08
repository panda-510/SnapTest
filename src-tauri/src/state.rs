use crate::config::StorageLayout;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::models::{AppConfig, RegionSnapshot, SessionInfo};
use std::sync::Mutex;

pub struct AppState {
    pub storage: StorageLayout,
    pub db: Mutex<Database>,
    pub config: Mutex<AppConfig>,
    pub capture_lock: Mutex<()>,
    pub pending_region: Mutex<Option<RegionSnapshot>>,
    pub toolbar_hidden_for_region: Mutex<bool>,
}

impl AppState {
    pub fn init() -> AppResult<Self> {
        let storage = StorageLayout::resolve()?;
        let mut config = storage.load_config();
        let db = Database::open(&storage.db_path)?;

        // Validate active_session_id on startup for crash recovery
        if let Some(ref sid) = config.active_session_id {
            if db.get_session(sid)?.is_none() {
                config.active_session_id = None;
                let _ = storage.save_config(&config);
            }
        }

        Ok(Self {
            storage,
            db: Mutex::new(db),
            config: Mutex::new(config),
            capture_lock: Mutex::new(()),
            pending_region: Mutex::new(None),
            toolbar_hidden_for_region: Mutex::new(false),
        })
    }

    pub fn require_active_session(&self) -> AppResult<SessionInfo> {
        let sid = {
            let cfg = self
                .config
                .lock()
                .map_err(|_| AppError::Window("Config mutex poisoned".into()))?;
            cfg.active_session_id.clone()
        };

        let sid = sid.ok_or(AppError::NoActiveSession)?;
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::Window("DB mutex poisoned".into()))?;
        db.get_session(&sid)?.ok_or(AppError::NoActiveSession)
    }
}
