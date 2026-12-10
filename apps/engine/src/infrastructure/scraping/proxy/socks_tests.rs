use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::ProxyForwarder;
use super::socks::{build_connect, connect, parse_request};
use crate::domain::scraping::request::ProxyConfig;

#[test]
fn parses_connect_and_absolute_form() {
    let (target, forward) =
        parse_request(b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com\r\n\r\n").unwrap();
    assert_eq!(target, "example.com:443");
    assert!(forward.is_none());

    let (target, forward) =
        parse_request(b"GET http://example.com/a?b=1 HTTP/1.1\r\nHost: example.com\r\n\r\n")
            .unwrap();
    assert_eq!(target, "example.com:80");
    assert_eq!(
        forward.unwrap(),
        b"GET /a?b=1 HTTP/1.1\r\nHost: example.com\r\n\r\n".to_vec()
    );
}

#[test]
fn sends_domain_names_to_the_proxy() {
    assert_eq!(
        build_connect("a.io", 443).unwrap(),
        vec![5, 1, 0, 3, 4, b'a', b'.', b'i', b'o', 1, 187]
    );
    assert_eq!(
        build_connect("10.0.0.1", 80).unwrap(),
        vec![5, 1, 0, 1, 10, 0, 0, 1, 0, 80]
    );
}

#[tokio::test]
async fn authenticates_and_connects() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.unwrap();
        let mut greeting = [0u8; 4];
        s.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [5, 2, 0, 2]);
        s.write_all(&[5, 2]).await.unwrap();
        let mut auth = [0u8; 9];
        s.read_exact(&mut auth).await.unwrap();
        assert_eq!(&auth, b"\x01\x03bob\x03pwd");
        s.write_all(&[1, 0]).await.unwrap();
        let mut req = [0u8; 11];
        s.read_exact(&mut req).await.unwrap();
        assert_eq!(req, [5, 1, 0, 3, 4, b'a', b'.', b'i', b'o', 1, 187]);
        s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
        s.write_all(b"pong").await.unwrap();
    });
    let creds = ("bob".to_owned(), "pwd".to_owned());
    let mut up = connect(&addr, Some(&creds), "a.io", 443).await.unwrap();
    let mut pong = [0u8; 4];
    up.read_exact(&mut pong).await.unwrap();
    assert_eq!(&pong, b"pong");
    server.await.unwrap();
}

#[tokio::test]
async fn reports_a_refused_password() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 13];
        s.read_exact(&mut buf[..4]).await.unwrap();
        s.write_all(&[5, 2]).await.unwrap();
        s.read_exact(&mut buf[..9]).await.unwrap();
        s.write_all(&[1, 1]).await.unwrap();
    });
    let creds = ("bob".to_owned(), "bad".to_owned());
    let err = connect(&addr, Some(&creds), "a.io", 443).await.unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
}

#[tokio::test]
async fn forwarder_tunnels_connect_through_socks5() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let socks_addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 64];
        s.read_exact(&mut buf[..4]).await.unwrap();
        s.write_all(&[5, 2]).await.unwrap();
        s.read_exact(&mut buf[..9]).await.unwrap();
        s.write_all(&[1, 0]).await.unwrap();
        s.read_exact(&mut buf[..11]).await.unwrap();
        s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
        let n = s.read(&mut buf).await.unwrap();
        s.write_all(&buf[..n]).await.unwrap();
    });
    let config = ProxyConfig {
        url: format!("socks5://bob:pwd@{socks_addr}"),
    };
    let forwarder = ProxyForwarder::start(&config).await.unwrap();
    let local = forwarder
        .chrome_flag()
        .trim_start_matches("--proxy-server=http://")
        .to_owned();
    let mut client = TcpStream::connect(local).await.unwrap();
    client
        .write_all(b"CONNECT a.io:443 HTTP/1.1\r\nHost: a.io:443\r\n\r\n")
        .await
        .unwrap();
    let mut reply = [0u8; 39];
    client.read_exact(&mut reply).await.unwrap();
    assert_eq!(&reply, b"HTTP/1.1 200 Connection Established\r\n\r\n");
    client.write_all(b"hello").await.unwrap();
    let mut echo = [0u8; 5];
    client.read_exact(&mut echo).await.unwrap();
    assert_eq!(&echo, b"hello");
}
