use std::io::Write;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use wgproxyrs::keys::generate_keypair;

use super::ProxyForwarder;
use super::wireguard_peer::{ECHO_PORT, spawn_peer};
use crate::domain::scraping::request::ProxyConfig;

fn get_free_udp() -> SocketAddr {
    UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

fn decode_key(b64: &str) -> [u8; 32] {
    STANDARD.decode(b64).unwrap().try_into().unwrap()
}

fn save_config(text: &str) -> tempfile::NamedTempFile {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(text.as_bytes()).unwrap();
    file
}

#[tokio::test]
async fn forwarder_tunnels_connect_through_wireguard() {
    let client_keys = generate_keypair();
    let peer_keys = generate_keypair();
    let client_addr = get_free_udp();
    let peer_addr = get_free_udp();
    let stop = Arc::new(AtomicBool::new(false));
    let peer = spawn_peer(
        decode_key(&peer_keys.private_key_b64),
        decode_key(&client_keys.public_key_b64),
        peer_addr,
        client_addr,
        Arc::clone(&stop),
    );
    let file = save_config(&format!(
        "[Interface]\nPrivateKey = {}\nAddress = 10.0.0.2/32\nDNS = 10.0.0.1\nListenPort = {}\n\n[Peer]\nPublicKey = {}\nAllowedIPs = 10.0.0.0/24\nEndpoint = {peer_addr}\n",
        client_keys.private_key_b64,
        client_addr.port(),
        peer_keys.public_key_b64,
    ));
    let config = ProxyConfig {
        url: format!("wireguard://{}", file.path().display()),
    };
    let forwarder = ProxyForwarder::start(&config).await.unwrap();
    let local = forwarder.get_proxy_url().replace("http://", "");
    let mut client = TcpStream::connect(local).await.unwrap();
    client
        .write_all(format!("CONNECT echo.test:{ECHO_PORT} HTTP/1.1\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut reply = [0u8; 39];
    client.read_exact(&mut reply).await.unwrap();
    assert_eq!(&reply, b"HTTP/1.1 200 Connection Established\r\n\r\n");
    client.write_all(b"hello").await.unwrap();
    let mut echo = [0u8; 5];
    client.read_exact(&mut echo).await.unwrap();
    assert_eq!(&echo, b"hello");
    stop.store(true, Ordering::Relaxed);
    peer.join().unwrap();
}

#[tokio::test]
async fn forwarder_refuses_a_config_without_dns() {
    let keys = generate_keypair();
    let file = save_config(&format!(
        "[Interface]\nPrivateKey = {}\nAddress = 10.0.0.2/32\n\n[Peer]\nPublicKey = {}\nAllowedIPs = 0.0.0.0/0\nEndpoint = 127.0.0.1:9\n",
        keys.private_key_b64, keys.public_key_b64,
    ));
    let config = ProxyConfig {
        url: format!("wireguard://{}", file.path().display()),
    };
    assert!(ProxyForwarder::start(&config).await.is_none());
}
