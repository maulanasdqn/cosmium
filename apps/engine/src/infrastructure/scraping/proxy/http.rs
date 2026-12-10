use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::upstream::Upstream;

pub(super) async fn tunnel(mut client: TcpStream, upstream: &Upstream) {
    let Upstream::Http { addr, auth_header } = upstream else {
        return;
    };
    let mut buf = vec![0u8; 8192];
    let n = match client.read(&mut buf).await {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    let request = String::from_utf8_lossy(buf.get(..n).unwrap_or_default());
    let (first_line, rest) = request.split_once("\r\n").unwrap_or((&request, ""));

    let mut injected = String::from(first_line);
    injected.push_str("\r\n");
    if let Some(a) = auth_header {
        injected.push_str("Proxy-Authorization: ");
        injected.push_str(a);
        injected.push_str("\r\n");
    }
    injected.push_str(rest);

    let Ok(mut up) = TcpStream::connect(addr).await else {
        return;
    };

    if up.write_all(injected.as_bytes()).await.is_err() {
        return;
    }

    if first_line.starts_with("CONNECT ") {
        let mut reply = Vec::new();
        let mut byte = [0u8; 1];
        while matches!(up.read(&mut byte).await, Ok(1)) {
            reply.push(byte[0]);
            if reply.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        if !reply.windows(4).any(|w| w == b" 200") {
            let _ = client.write_all(&reply).await;
            return;
        }
        let _ = client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await;
    }

    let _ = tokio::io::copy_bidirectional(&mut client, &mut up).await;
}
