use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("cosmium server returned {status}: {message}")]
    Server { status: u16, message: String },
    #[error(
        "request to the cosmium server failed: {0}; start `cosmium serve` or check COSMIUM_URL"
    )]
    Request(#[from] reqwest::Error),
    #[error(
        "cosmium server sent a body that is not the expected JSON: {0}; use a server of the same version"
    )]
    Decode(#[from] serde_json::Error),
}
