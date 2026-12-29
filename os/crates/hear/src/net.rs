//! What both ways to speech to text share: a safe address, the certificates and how a query is written.
use std::{io, sync::Arc};
use tokio_tungstenite::tungstenite::http::Uri;

/// `address` with `query`. Only an encrypted one of the `secure` scheme, or the `plain` one to this computer itself.
pub fn address(address: &str, query: &str, secure: &str, plain: &str) -> io::Result<Uri> {
    let refused = || io::Error::other("speech to text: not a secure address");
    let uri: Uri = format!("{address}?{query}")
        .parse()
        .map_err(|_| refused())?;
    let here = matches!(uri.host(), Some("127.0.0.1" | "[::1]"));
    match uri.scheme_str() {
        Some(scheme) if scheme == secure || (scheme == plain && here) => Ok(uri),
        _ => Err(refused()),
    }
}

/// `values` as a query, in their order.
pub fn query<'a>(values: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let pairs = values.into_iter();
    let pairs: Vec<String> = pairs
        .map(|(name, value)| format!("{name}={}", escaped(value)))
        .collect();
    pairs.join("&")
}

/// Letters and digits stay, every other byte is written as `%XX`.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn tls() -> io::Result<rustls::ClientConfig> {
    #[allow(unused_mut)]
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    #[cfg(test)]
    roots.add(include_bytes!("ear/tests/sealed/ca.der").to_vec().into()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_goes_only_where_it_is_safe() {
        for (to, taken) in [
            ("wss://example.com/v1/ws", true),
            ("ws://127.0.0.1:4000/ws", true),
            ("ws://[::1]:4000/ws", true),
            ("ws://example.com/ws", false),
            ("ws://127.0.0.1.example.com/ws", false),
            ("ws://127.0.0.1@example.com/ws", false),
            ("https://example.com/ws", false),
            ("", false),
        ] {
            assert_eq!(address(to, "a=b", "wss", "ws").is_ok(), taken, "{to}");
        }
    }

    #[test]
    fn a_term_can_not_add_to_the_query() {
        let query = query([("keyterm", "Hey Lamp&model=x"), ("keyterm", "Đèn")]);
        assert_eq!(
            query,
            "keyterm=Hey%20Lamp%26model%3Dx&keyterm=%C4%90%C3%A8n"
        );
    }
}
