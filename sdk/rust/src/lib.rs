mod client;
mod error;
mod proxy;
mod scrape;
mod session;

pub use client::{Client, Health};
pub use error::ClientError;
pub use proxy::{ProxyGuard, ProxyPolicy};
pub use scrape::{ScrapeOptions, ScrapeResult};
pub use session::{Session, SessionOptions};
