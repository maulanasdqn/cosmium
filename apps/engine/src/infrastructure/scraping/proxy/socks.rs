use std::io::{Error, ErrorKind, Result};
use std::net::IpAddr;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::upstream::Upstream;

pub(super) const BAD_GATEWAY: &[u8] = b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n";

pub(super) async fn tunnel(mut client: TcpStream, upstream: &Upstream) {
    let Upstream::Socks5 { addr, credentials } = upstream else {
        return;
    };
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
    let Some((host, port)) = split_host_port(&target) else {
        let _ = client.write_all(BAD_GATEWAY).await;
        return;
    };
    let mut up = match connect(addr, credentials.as_ref(), host, port).await {
        Ok(up) => up,
        Err(e) => {
            tracing::warn!(error = %e, "SOCKS5 connect failed");
            let _ = client.write_all(BAD_GATEWAY).await;
            return;
        }
    };
    let sent = match forward {
        Some(bytes) => up.write_all(&bytes).await,
        None => {
            client
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .await
        }
    };
    if sent.is_ok() {
        let _ = tokio::io::copy_bidirectional(&mut client, &mut up).await;
    }
}

pub(super) fn parse_request(head: &[u8]) -> Option<(String, Option<Vec<u8>>)> {
    let line_end = head.windows(2).position(|w| w == b"\r\n")?;
    let line = std::str::from_utf8(head.get(..line_end)?).ok()?;
    let mut parts = line.split(' ');
    let method = parts.next()?;
    let target = parts.next()?;
    let version = parts.next()?;
    if method == "CONNECT" {
        return Some((target.to_owned(), None));
    }
    let rest = target.strip_prefix("http://")?;
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| {
        (rest.get(..i).unwrap_or(rest), rest.get(i..).unwrap_or("/"))
    });
    let authority = if authority.contains(':') && !authority.ends_with(']') {
        authority.to_owned()
    } else {
        format!("{authority}:80")
    };
    let mut forward = format!("{method} {path} {version}").into_bytes();
    forward.extend_from_slice(head.get(line_end..)?);
    Some((authority, Some(forward)))
}

pub(super) fn split_host_port(target: &str) -> Option<(&str, u16)> {
    let (host, port) = target.rsplit_once(':')?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    Some((host, port.parse().ok()?))
}

pub(super) async fn connect(
    proxy: &str,
    credentials: Option<&(String, String)>,
    host: &str,
    port: u16,
) -> Result<TcpStream> {
    let mut s = TcpStream::connect(proxy).await?;
    let greeting: &[u8] = if credentials.is_some() {
        &[5, 2, 0, 2]
    } else {
        &[5, 1, 0]
    };
    s.write_all(greeting).await?;
    let mut choice = [0u8; 2];
    s.read_exact(&mut choice).await?;
    match (choice, credentials) {
        ([5, 0], _) => {}
        ([5, 2], Some((user, pass))) => {
            s.write_all(&build_auth(user, pass)?).await?;
            let mut status = [0u8; 2];
            s.read_exact(&mut status).await?;
            if status[1] != 0 {
                return Err(Error::new(
                    ErrorKind::PermissionDenied,
                    "SOCKS5 server refused the user name or password",
                ));
            }
        }
        _ => {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "SOCKS5 server accepts no offered auth method",
            ));
        }
    }
    s.write_all(&build_connect(host, port)?).await?;
    let mut reply = [0u8; 4];
    s.read_exact(&mut reply).await?;
    if reply[1] != 0 {
        return Err(Error::other(format!(
            "SOCKS5 server refused the connect with code {}",
            reply[1]
        )));
    }
    let skip = match reply[3] {
        1 => 4,
        4 => 16,
        3 => usize::from(s.read_u8().await?),
        _ => {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "SOCKS5 reply has an unknown address type",
            ));
        }
    };
    let mut bound = vec![0u8; skip + 2];
    s.read_exact(&mut bound).await?;
    Ok(s)
}

fn get_len(field: &str) -> Result<u8> {
    u8::try_from(field.len()).map_err(|_| {
        Error::new(
            ErrorKind::InvalidInput,
            "SOCKS5 field is longer than 255 bytes",
        )
    })
}

fn build_auth(user: &str, pass: &str) -> Result<Vec<u8>> {
    let mut out = vec![1, get_len(user)?];
    out.extend_from_slice(user.as_bytes());
    out.push(get_len(pass)?);
    out.extend_from_slice(pass.as_bytes());
    Ok(out)
}

pub(super) fn build_connect(host: &str, port: u16) -> Result<Vec<u8>> {
    let mut out = vec![5, 1, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            out.push(1);
            out.extend_from_slice(&ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            out.push(4);
            out.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            out.push(3);
            out.push(get_len(host)?);
            out.extend_from_slice(host.as_bytes());
        }
    }
    out.extend_from_slice(&port.to_be_bytes());
    Ok(out)
}
