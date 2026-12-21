//! Testes de `guard.rs`.

use super::*;

fn allowed(method: Method, headers: &[(&'static str, &'static str)]) -> bool {
    let map = headers
        .iter()
        .map(|(k, v)| {
            (
                header::HeaderName::from_static(k),
                HeaderValue::from_static(v),
            )
        })
        .collect();
    let hosts = ["localhost", "127.0.0.1", "[::1]"].map(String::from);
    check(&method, &map, &hosts).is_ok()
}

#[test]
fn only_known_host_names_are_served() {
    for host in ["localhost:8080", "LOCALHOST", "127.0.0.1:80", "[::1]:8080"] {
        assert!(allowed(Method::GET, &[("host", host)]), "{host}");
    }
    for host in ["evil.example:8080", "localhost.evil.example", ""] {
        assert!(!allowed(Method::GET, &[("host", host)]), "{host}");
    }
    assert!(!allowed(Method::GET, &[]));
}

#[test]
fn other_sites_cannot_change_anything() {
    let host = ("host", "localhost:8080");
    let ok = ("origin", "http://localhost:8080");
    assert!(allowed(Method::POST, &[host, ok]));
    assert!(allowed(Method::POST, &[host]));
    for origin in ["https://evil.example", "http://localhost:3000", "null"] {
        assert!(!allowed(Method::POST, &[host, ("origin", origin)]));
        assert!(!allowed(Method::DELETE, &[host, ("origin", origin)]));
    }
    assert!(!allowed(
        Method::POST,
        &[host, ("sec-fetch-site", "cross-site")]
    ));
}
