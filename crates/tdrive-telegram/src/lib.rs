pub mod backend;
pub mod error;
pub mod grammers_backend;
pub mod mock;
pub mod proxy;
pub mod session_store;
pub mod types;

pub use backend::{ProgressCallback, TelegramBackend};
pub use error::{TelegramError, TelegramResult};
pub use grammers_backend::GrammersTelegramBackend;
pub use mock::MockTelegramBackend;
pub use proxy::{
    MTPROXY_SUPPORT_NOTE, TELEGRAM_DC2_ADDR, build_proxy_url, format_proxy_redacted,
    test_connection,
};
pub use session_store::DpapiSession;
pub use types::{
    LoginChallenge, ProxyTestResult, RemoteMessage, SignInOutcome, SyncUpdate, TelegramUser,
};
