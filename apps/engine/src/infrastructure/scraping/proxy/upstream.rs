use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Upstream {
    Http {
        addr: String,
        auth_header: Option<String>,
    },
    Socks5 {
        addr: String,
        credentials: Option<(String, String)>,
    },
    WireGuard {
        config_path: PathBuf,
    },
}

impl Upstream {
    pub(super) fn parse(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://").unwrap_or(("http", url));
        if scheme.eq_ignore_ascii_case("wireguard") {
            return Some(Self::WireGuard {
                config_path: PathBuf::from(decode_percent(rest)),
            });
        }
        let (userinfo, addr) = match rest.rsplit_once('@') {
            Some((userinfo, addr)) => (Some(userinfo), addr),
            None => (None, rest),
        };
        let addr = addr.trim_end_matches('/').to_owned();
        match scheme.to_ascii_lowercase().as_str() {
            "http" | "https" => Some(Self::Http {
                addr,
                auth_header: userinfo
                    .map(|u| format!("Basic {}", STANDARD.encode(decode_percent(u)))),
            }),
            "socks5" | "socks5h" => {
                let credentials = userinfo.map(|u| {
                    let (user, pass) = u.split_once(':').unwrap_or((u, ""));
                    (decode_percent(user), decode_percent(pass))
                });
                Some(Self::Socks5 { addr, credentials })
            }
            _ => None,
        }
    }
}

fn decode_percent(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        if let (b'%', Some(v)) = (b, hex) {
            out.push(v);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::Upstream;

    #[test]
    fn parses_http_with_and_without_auth() {
        assert_eq!(
            Upstream::parse("http://u:p@10.0.0.1:3128"),
            Some(Upstream::Http {
                addr: "10.0.0.1:3128".to_owned(),
                auth_header: Some("Basic dTpw".to_owned()),
            })
        );
        assert_eq!(
            Upstream::parse("10.0.0.1:3128"),
            Some(Upstream::Http {
                addr: "10.0.0.1:3128".to_owned(),
                auth_header: None,
            })
        );
    }

    #[test]
    fn parses_socks5_and_decodes_credentials() {
        assert_eq!(
            Upstream::parse("socks5://user-zone%40x:p%3Ass@proxy.example:1080"),
            Some(Upstream::Socks5 {
                addr: "proxy.example:1080".to_owned(),
                credentials: Some(("user-zone@x".to_owned(), "p:ss".to_owned())),
            })
        );
        assert!(matches!(
            Upstream::parse("socks5h://proxy.example:1080"),
            Some(Upstream::Socks5 {
                credentials: None,
                ..
            })
        ));
    }

    #[test]
    fn parses_wireguard_config_path() {
        assert_eq!(
            Upstream::parse("wireguard:///etc/wg/de%20fra.conf"),
            Some(Upstream::WireGuard {
                config_path: "/etc/wg/de fra.conf".into(),
            })
        );
    }

    #[test]
    fn rejects_unknown_scheme() {
        assert_eq!(Upstream::parse("ftp://proxy.example:21"), None);
    }
}
