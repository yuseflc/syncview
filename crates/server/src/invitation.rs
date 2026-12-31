//! Página que abre la app desde un enlace de Discord, donde los esquemas propios no son
//! clicables.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::header::{
    ACCEPT_LANGUAGE, CACHE_CONTROL, CONTENT_SECURITY_POLICY, HOST, REFERRER_POLICY,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use protocol::RoomCode;

use crate::App;

const TEMPLATE: &str = include_str!("invitation.html");

/// Lo que dice la página en un idioma. En `title` y `heading`, `{{code}}` es el código de la sala.
struct Texts {
    lang: &'static str,
    title: &'static str,
    /// Título y resumen con los que Discord y otras apps enseñan el enlace.
    preview: &'static str,
    summary: &'static str,
    heading: &'static str,
    steps: &'static str,
    open: &'static str,
    missing: &'static str,
    download: &'static str,
    ask: &'static str,
    invalid: &'static str,
}

const ENGLISH: Texts = Texts {
    lang: "en",
    title: "Room {{code}} on SyncView",
    preview: "You’re invited to a SyncView room",
    summary: "Open the link to watch the video in sync with everyone else.",
    heading: "You’re invited to room {{code}}",
    steps: "Your browser will ask for permission to open SyncView. If nothing shows up, press the button.",
    open: "Open SyncView",
    missing: "Don’t have the app?",
    download: "Download it here",
    ask: "Ask whoever invited you for it.",
    invalid: "This invitation link isn’t valid.",
};

const SPANISH: Texts = Texts {
    lang: "es",
    title: "Sala {{code}} en SyncView",
    preview: "Te esperan en una sala de SyncView",
    summary: "Abre el enlace para ver el vídeo a la vez que los demás.",
    heading: "Te esperan en la sala {{code}}",
    steps: "El navegador te pedirá permiso para abrir SyncView. Si no aparece nada, pulsa el botón.",
    open: "Abrir SyncView",
    missing: "¿No tienes la app?",
    download: "Descárgala aquí",
    ask: "Pídesela a quien te ha invitado.",
    invalid: "Este enlace de invitación no es válido.",
};

pub(crate) async fn page(
    State(app): State<Arc<App>>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    let texts = preferred(&headers);
    let Ok(code) = code.parse::<RoomCode>() else {
        return (StatusCode::NOT_FOUND, texts.invalid).into_response();
    };
    // La app necesita saber de qué servidor es la sala. Pide confirmación si no es el suyo.
    let server = headers
        .get(HOST)
        .and_then(|host| host.to_str().ok())
        .filter(|host| is_plain_host(host))
        .map(|host| format!("?server={host}"))
        .unwrap_or_default();
    let download = app.config.download.as_ref().map_or_else(
        || texts.ask.to_owned(),
        |url| {
            let url = escape(url.as_str());
            format!(r#"<a href="{url}">{}</a>."#, texts.download)
        },
    );
    // Los textos van primero: algunos llevan dentro el código.
    let html = TEMPLATE
        .replace("{{lang}}", texts.lang)
        .replace("{{title}}", texts.title)
        .replace("{{preview}}", texts.preview)
        .replace("{{summary}}", texts.summary)
        .replace("{{heading}}", texts.heading)
        .replace("{{steps}}", texts.steps)
        .replace("{{open}}", texts.open)
        .replace("{{missing}}", texts.missing)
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

/// Español si el navegador lo prefiere al inglés. En los demás casos, inglés.
fn preferred(headers: &HeaderMap) -> &'static Texts {
    let accepted = headers
        .get(ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let mut best: (f32, &Texts) = (0.0, &ENGLISH);
    // Por ejemplo, «es-ES,es;q=0.9,en;q=0.8». A igual peso, gana el primero.
    for entry in accepted.split(',') {
        let mut parts = entry.split(';').map(str::trim);
        let language = parts.next().and_then(|tag| tag.split('-').next());
        let texts = match language.unwrap_or_default().to_ascii_lowercase().as_str() {
            "en" => &ENGLISH,
            "es" => &SPANISH,
            _ => continue,
        };
        let weight = parts
            .find_map(|part| part.strip_prefix("q="))
            .map_or(1.0, |weight| weight.parse().unwrap_or(0.0));
        if weight > best.0 {
            best = (weight, texts);
        }
    }
    best.1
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
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn the_page_speaks_spanish_only_to_whoever_prefers_it() {
        let lang = |accepted: &'static str| {
            let value = HeaderValue::from_static(accepted);
            preferred(&HeaderMap::from_iter([(ACCEPT_LANGUAGE, value)])).lang
        };
        assert_eq!(preferred(&HeaderMap::new()).lang, "en");
        for spanish in [
            "es",
            "es-ES,es;q=0.9,en;q=0.8",
            "ES-mx",
            "ca, es;q=0.8, en;q=0.5",
            "en;q=0.5, es;q=0.7",
            "es, en",
        ] {
            assert_eq!(lang(spanish), "es", "{spanish}");
        }
        for english in [
            "",
            "en-US,en;q=0.9,es;q=0.8",
            "en, es",
            "fr-FR, fr;q=0.9",
            "*",
            "es;q=0",
            "es;q=x",
            "est",
        ] {
            assert_eq!(lang(english), "en", "{english}");
        }
    }

    #[test]
    fn hosts_that_could_break_the_page_are_rejected() {
        assert!(is_plain_host("sync.example.com"));
        assert!(is_plain_host("127.0.0.1:8080"));
        for bad in ["", "a\"><script>", "a b", "a/../b", "a?x=1", "user@host"] {
            assert!(!is_plain_host(bad), "{bad}");
        }
    }
}
