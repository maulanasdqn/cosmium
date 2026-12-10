mod http;
mod socks;
#[cfg(test)]
mod socks_tests;
mod upstream;

use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::TcpListener;

use crate::domain::scraping::request::ProxyConfig;

use upstream::Upstream;

pub struct ProxyForwarder {
    local_addr: SocketAddr,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for ProxyForwarder {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

impl ProxyForwarder {
    pub async fn start(config: &ProxyConfig) -> Option<Self> {
        let upstream = Arc::new(Upstream::parse(&config.url)?);
        let listener = TcpListener::bind("127.0.0.1:0").await.ok()?;
        let local_addr = listener.local_addr().ok()?;

        let handle = tokio::spawn(async move {
            loop {
                let Ok((client, _)) = listener.accept().await else {
                    break;
                };
                let up = Arc::clone(&upstream);
                tokio::spawn(async move {
                    match up.as_ref() {
                        Upstream::Http { .. } => http::tunnel(client, &up).await,
                        Upstream::Socks5 { .. } => socks::tunnel(client, &up).await,
                    }
                });
            }
        });

        Some(Self { local_addr, handle })
    }

    pub fn chrome_flag(&self) -> String {
        format!("--proxy-server=http://{}", self.local_addr)
    }
}
