//! Página que abre la app desde un enlace de Discord, donde los esquemas propios no son
//! clicables.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, HOST, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use protocol::RoomCode;

use crate::App;

const TEMPLATE: &str = include_str!("invitation.html");

pub(crate) async fn page(
    State(app): State<Arc<App>>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Ok(code) = code.parse::<RoomCode>() else {
        return (
            StatusCode::NOT_FOUND,
            "Este enlace de invitación no es válido.",
        )
            .into_response();
    };
    // La app necesita saber de qué servidor es la sala. Pide confirmación si no es el suyo.
    let server = headers
        .get(HOST)
        .and_then(|host| host.to_str().ok())
        .filter(|host| is_plain_host(host))
        .map(|host| format!("?server={host}"))
        .unwrap_or_default();
    let download = app.config.download.as_ref().map_or_else(
        || "Pídesela a quien te ha invitado.".to_owned(),
        |url| format!(r#"<a href="{}">Descárgala aquí</a>."#, escape(url.as_str())),
    );
    let html = TEMPLATE
        .replace("{{code}}", code.as_ref())
        .replace("{{link}}", &format!("syncview://join/{code}{server}"))
        .replace("{{download}}", &download);
    let security = [
        (
            CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
        (REFERRER_POLICY, "no-referrer"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (CACHE_CONTROL, "no-store"),
    ];
    (security, Html(html)).into_response()
}

/// La cabecera la escribe el cliente: solo se acepta un nombre o IP con puerto opcional.
fn is_plain_host(host: &str) -> bool {
    !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_that_could_break_the_page_are_rejected() {
        assert!(is_plain_host("sync.example.com"));
        assert!(is_plain_host("127.0.0.1:8080"));
        for bad in ["", "a\"><script>", "a b", "a/../b", "a?x=1", "user@host"] {
            assert!(!is_plain_host(bad), "{bad}");
        }
    }
}
