mod http;
mod socks;
#[cfg(test)]
mod socks_tests;
mod upstream;
mod wireguard;
#[cfg(test)]
mod wireguard_peer;
#[cfg(test)]
mod wireguard_tests;

use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::TcpListener;
use wgproxyrs::stack::EngineHandle;

use crate::domain::scraping::request::ProxyConfig;

use upstream::Upstream;

pub struct ProxyForwarder {
    local_addr: SocketAddr,
    handle: tokio::task::JoinHandle<()>,
    engine: Option<EngineHandle>,
}

impl Drop for ProxyForwarder {
    fn drop(&mut self) {
        self.handle.abort();
        if let Some(engine) = &self.engine {
            engine.stop();
        }
    }
}

impl ProxyForwarder {
    pub async fn start(config: &ProxyConfig) -> Option<Self> {
        let upstream = Arc::new(Upstream::parse(&config.url)?);
        let listener = TcpListener::bind("127.0.0.1:0").await.ok()?;
        let local_addr = listener.local_addr().ok()?;
        let engine = match upstream.as_ref() {
            Upstream::WireGuard { config_path } => {
                match wireguard::start_engine(config_path).await {
                    Ok(engine) => Some(engine),
                    Err(e) => {
                        tracing::warn!(error = %e, path = %config_path.display(), "WireGuard tunnel failed to start");
                        return None;
                    }
                }
            }
            Upstream::Http { .. } | Upstream::Socks5 { .. } => None,
        };
        let tunnel_engine = engine.clone();

        let handle = tokio::spawn(async move {
            loop {
                let Ok((client, _)) = listener.accept().await else {
                    break;
                };
                let up = Arc::clone(&upstream);
                let engine = tunnel_engine.clone();
                tokio::spawn(async move {
                    match (up.as_ref(), engine) {
                        (Upstream::Http { .. }, _) => http::tunnel(client, &up).await,
                        (Upstream::Socks5 { .. }, _) => socks::tunnel(client, &up).await,
                        (Upstream::WireGuard { .. }, Some(engine)) => {
                            wireguard::tunnel(client, &engine).await;
                        }
                        (Upstream::WireGuard { .. }, None) => {}
                    }
                });
            }
        });

        Some(Self {
            local_addr,
            handle,
            engine,
        })
    }

    pub fn get_proxy_url(&self) -> String {
        format!("http://{}", self.local_addr)
    }

    pub fn chrome_flag(&self) -> String {
        format!("--proxy-server={}", self.get_proxy_url())
    }
}
