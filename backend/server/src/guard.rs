//! Proteção contra outros sites abertos no mesmo navegador.
//!
//! O servidor não tem login e escuta em `localhost`; sem estas verificações, qualquer página da web
//! poderia usá-lo. O nome em `Host` precisa ser conhecido (evita *DNS rebinding*) e pedidos que
//! alteram algo precisam vir da própria interface (evita CSRF).

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

use crate::error::ApiError;

/// Nome sem a porta: `localhost:8080` → `localhost`, `[::1]:8080` → `[::1]`.
fn hostname(authority: &str) -> &str {
    match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => authority,
    }
}

fn check(method: &Method, headers: &HeaderMap, allowed: &[String]) -> Result<(), ApiError> {
    let text = |name| {
        headers
            .get(name)
            .and_then(|v: &HeaderValue| v.to_str().ok())
    };
    let host = text(header::HOST).unwrap_or_default();
    if !allowed
        .iter()
        .any(|a| a.eq_ignore_ascii_case(hostname(host)))
    {
        return Err(ApiError::new(
            "forbidden",
            "endereço não autorizado; inclua-o em ERC_ALLOWED_HOSTS",
        ));
    }
    if method == Method::GET || method == Method::HEAD {
        return Ok(());
    }
    // Ferramentas de linha de comando não enviam estes cabeçalhos; navegadores sempre enviam.
    let same_origin = match text(header::ORIGIN) {
        Some(origin) => origin
            .split_once("://")
            .is_some_and(|(_, authority)| authority.eq_ignore_ascii_case(host)),
        None => text(header::HeaderName::from_static("sec-fetch-site"))
            .is_none_or(|site| site == "same-origin" || site == "none"),
    };
    if same_origin {
        Ok(())
    } else {
        Err(ApiError::new("forbidden", "pedido vindo de outro site"))
    }
}

pub async fn local_only(
    State(allowed): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = match check(request.method(), request.headers(), &allowed) {
        Ok(()) => next.run(request).await,
        Err(e) => e.into_response(),
    };
    let headers = response.headers_mut();
    for (name, value) in [
        ("cross-origin-resource-policy", "same-origin"),
        ("x-content-type-options", "nosniff"),
        ("cache-control", "no-store"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

#[cfg(test)]
#[path = "guard_test.rs"]
mod tests;
