//! Platform-independent engine behind NOTPlayer: ad blocking, subtitles and
//! English -> Kurdish Sorani translation. No UI or webview code lives here, so
//! everything can be tested with plain `cargo test`.

pub mod account;
pub mod http;
pub mod icons;
pub mod library;
#[cfg(feature = "offline")]
pub mod offline;
pub mod opensubs;
pub mod search;
pub mod shield;
pub mod sites;
pub mod subs;
pub mod titles;
pub mod translate;
pub mod update;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network: {0}")]
    Network(String),
    #[error("http status {status}: {message}")]
    Status { status: u16, message: String },
    /// Asking again today is pointless, unlike with an ordinary status 429.
    #[error("used up for today: {0}")]
    Daily(String),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("unreadable subtitle: {0}")]
    Subtitle(String),
    #[error("translation: {0}")]
    Translate(String),
    #[error("missing key")]
    MissingKey,
    #[error("offline model: {0}")]
    Offline(String),
    #[error("list of sites: {0}")]
    List(String),
    #[error("the downloaded update is damaged")]
    Damaged,
    /// Signing in or keeping the lists on the server. Holds the code itself.
    #[error("account: {0}")]
    Account(&'static str),
    #[error("cancelled")]
    Cancelled,
}

impl Error {
    /// Stable code the interface maps to a Kurdish message.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Network(_) => "network",
            Error::Status { status: 401 | 403, .. } => "badKey",
            Error::Status { status: 400, message } if message.to_lowercase().contains("api key") => "badKey",
            Error::Status { status: 400, message } if message.to_lowercase().contains("location") => "region",
            Error::Status { status: 429, .. } => "rateLimit",
            Error::Daily(_) => "dailyLimit",
            Error::Status { status: 404, .. } => "notFound",
            Error::Status { .. } => "server",
            Error::Io(_) => "file",
            Error::Subtitle(_) => "badSubtitle",
            Error::Translate(_) => "translate",
            Error::MissingKey => "missingKey",
            Error::Offline(_) => "offline",
            Error::List(_) => "list",
            Error::Damaged => "damaged",
            Error::Account(code) => code,
            Error::Cancelled => "cancelled",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
