use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image processing error: {0}")]
    Image(#[from] image::ImageError),

    #[error("Excel export error: {0}")]
    Excel(#[from] rust_xlsxwriter::XlsxError),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Screen capture permission denied: {0}")]
    PermissionDenied(String),

    #[error("Capture failed: {0}")]
    CaptureFailed(String),

    #[error("No active session selected")]
    NoActiveSession,

    #[error("Session is paused")]
    SessionPaused,

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Window error: {0}")]
    Window(String),
}

#[derive(Debug, Serialize)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let code = match self {
            AppError::PermissionDenied(_) => "PERMISSION_DENIED",
            AppError::NoActiveSession => "NO_ACTIVE_SESSION",
            AppError::SessionPaused => "SESSION_PAUSED",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::InvalidInput(_) => "INVALID_INPUT",
            AppError::CaptureFailed(_) => "CAPTURE_FAILED",
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::Excel(_) => "EXCEL_ERROR",
            AppError::Image(_) => "IMAGE_ERROR",
            AppError::Io(_) => "IO_ERROR",
            AppError::Serde(_) => "SERDE_ERROR",
            AppError::Window(_) => "WINDOW_ERROR",
        };
        ErrorPayload {
            code: code.to_string(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
