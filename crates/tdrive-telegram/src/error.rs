use thiserror::Error;

pub type TelegramResult<T> = Result<T, TelegramError>;

#[derive(Debug, Error)]
pub enum TelegramError {
    #[error("Telegram rate limit (FLOOD_WAIT): retry after {seconds}s")]
    FloodWait { seconds: u64 },

    #[error("Telegram file reference expired; message must be refreshed")]
    FileReferenceExpired,

    #[error("Two-factor authentication password required")]
    PasswordRequired { hint: Option<String> },

    #[error("Invalid login code")]
    InvalidCode,

    #[error("Invalid two-factor authentication password")]
    InvalidPassword,

    #[error("Invalid phone number")]
    PhoneNumberInvalid,

    #[error("Invalid Telegram API ID or API hash")]
    ApiCredentialsInvalid,

    #[error("Login code expired; request a new code")]
    CodeExpired,

    #[error("Account sign-up is not supported in T-Drive")]
    SignUpRequired,

    #[error("Session is not authorized; sign in first")]
    Unauthorized,

    #[error("Network error: {0}")]
    Network(String),

    #[error("Proxy error: {0}")]
    Proxy(String),

    #[error("Message or file not found: {0}")]
    NotFound(String),

    #[error("Upload verification failed: expected {expected} bytes, got {actual} bytes")]
    VerifyMismatch { expected: u64, actual: u64 },

    #[error("Backend error: {0}")]
    Backend(String),
}

impl TelegramError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::FloodWait { .. } => "FLOOD_WAIT",
            Self::FileReferenceExpired => "FILE_REFERENCE_EXPIRED",
            Self::PasswordRequired { .. } => "SESSION_PASSWORD_NEEDED",
            Self::InvalidCode => "PHONE_CODE_INVALID",
            Self::InvalidPassword => "PASSWORD_HASH_INVALID",
            Self::PhoneNumberInvalid => "PHONE_NUMBER_INVALID",
            Self::ApiCredentialsInvalid => "API_CREDENTIALS_INVALID",
            Self::CodeExpired => "PHONE_CODE_EXPIRED",
            Self::SignUpRequired => "SIGN_UP_REQUIRED",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Network(_) => "NETWORK_ERROR",
            Self::Proxy(_) => "PROXY_ERROR",
            Self::NotFound(_) => "NOT_FOUND",
            Self::VerifyMismatch { .. } => "VERIFY_MISMATCH",
            Self::Backend(_) => "BACKEND_ERROR",
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::FloodWait { .. } | Self::FileReferenceExpired | Self::Network(_)
        )
    }
}
