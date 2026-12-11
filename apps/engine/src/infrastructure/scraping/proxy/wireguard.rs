use std::io::{Error, ErrorKind, Result};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{Receiver, Sender};
use wgproxyrs::config::{Config, resolve_mtu};
use wgproxyrs::stack::{EngineConfig, EngineHandle, PeerTunnel, spawn_engine};
use wgproxyrs::tunnel::{Transport, UdpTransport, WgTunnel, shared_udp_transports};

use super::socks::{BAD_GATEWAY, parse_request, split_host_port};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) async fn start_engine(config_path: &Path) -> Result<EngineHandle> {
    let text = tokio::fs::read_to_string(config_path).await?;
    let config = Config::parse(&text).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
    if config.peers.is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "the WireGuard config has no [Peer] section; add one",
        ));
    }
    if config.interface.dns.is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "the WireGuard config has no DNS server; add DNS to [Interface] so DNS does not leak",
        ));
    }
    let mut endpoints = Vec::with_capacity(config.peers.len());
    for peer in &config.peers {
        let addr = tokio::net::lookup_host(&peer.endpoint)
            .await?
            .next()
            .ok_or_else(|| Error::new(ErrorKind::NotFound, peer.endpoint.clone()))?;
        endpoints.push(addr);
    }
    let transports = build_transports(&endpoints, config.interface.listen_port.unwrap_or(0))?;
    let peers = config
        .peers
        .iter()
        .zip(transports)
        .map(|(peer, transport)| PeerTunnel {
            tunnel: WgTunnel::new(
                config.interface.private_key,
                peer.public_key,
                peer.preshared_key,
                peer.persistent_keepalive,
                transport,
            ),
            allowed_ips: peer.allowed_ips.clone(),
            endpoint: peer.endpoint.clone(),
        })
        .collect();
    let (engine, _thread) = spawn_engine(
        peers,
        EngineConfig {
            addresses: config.interface.addresses.clone(),
            dns_servers: config.interface.dns.clone(),
            mtu: usize::from(resolve_mtu(None, config.interface.mtu)),
        },
    );
    let started = Instant::now();
    while !engine.is_up() {
        if started.elapsed() > HANDSHAKE_TIMEOUT {
            engine.stop();
            return Err(Error::new(
                ErrorKind::TimedOut,
                "the WireGuard handshake did not complete in 10 s; check the peer endpoint and keys",
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(engine)
}

fn build_transports(endpoints: &[SocketAddr], port: u16) -> Result<Vec<Box<dyn Transport>>> {
    if let [endpoint] = endpoints {
        let bind = SocketAddr::new(get_unspecified(endpoint.is_ipv6()), port);
        return Ok(vec![Box::new(UdpTransport::new(bind, *endpoint)?)]);
    }
    let bind = SocketAddr::new(
        get_unspecified(endpoints.iter().all(SocketAddr::is_ipv6)),
        port,
    );
    Ok(shared_udp_transports(bind, endpoints)?
        .into_iter()
        .map(|t| Box::new(t) as Box<dyn Transport>)
        .collect())
}

const fn get_unspecified(is_ipv6: bool) -> IpAddr {
    if is_ipv6 {
        IpAddr::V6(Ipv6Addr::UNSPECIFIED)
    } else {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    }
}

pub(super) async fn tunnel(mut client: TcpStream, engine: &EngineHandle) {
    let mut buf = vec![0u8; 8192];
    let n = match client.read(&mut buf).await {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let head = buf.get(..n).unwrap_or_default();
    let Some((target, forward)) = parse_request(head) else {
        let _ = client.write_all(BAD_GATEWAY).await;
        return;
    };
    let (to_stack, from_stack) = match open_stream(engine, &target).await {
        Ok(stream) => stream,
        Err(e) => {
            tracing::warn!(error = %e, "WireGuard connect failed");
            let _ = client.write_all(BAD_GATEWAY).await;
            return;
        }
    };
    let sent = match forward {
        Some(bytes) => to_stack.send(bytes).await.is_ok(),
        None => client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .is_ok(),
    };
    if sent {
        relay(client, to_stack, from_stack).await;
    }
}

async fn open_stream(
    engine: &EngineHandle,
    target: &str,
) -> Result<(Sender<Vec<u8>>, Receiver<Vec<u8>>)> {
    let (host, port) = split_host_port(target)
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, target.to_owned()))?;
    let ip = engine.resolve(host).await.map_err(Error::other)?;
    engine
        .open_stream(SocketAddr::new(ip, port))
        .await
        .map_err(Error::other)
}

async fn relay(client: TcpStream, to_stack: Sender<Vec<u8>>, mut from_stack: Receiver<Vec<u8>>) {
    let (mut reader, mut writer) = client.into_split();
    let upload = async move {
        let mut buf = vec![0u8; 16384];
        while let Ok(n) = reader.read(&mut buf).await {
            let Some(chunk) = buf.get(..n).filter(|c| !c.is_empty()) else {
                break;
            };
            if to_stack.send(chunk.to_vec()).await.is_err() {
                break;
            }
        }
    };
    let download = async move {
        while let Some(chunk) = from_stack.recv().await {
            if writer.write_all(&chunk).await.is_err() {
                break;
            }
        }
        let _ = writer.shutdown().await;
    };
    tokio::join!(upload, download);
}
