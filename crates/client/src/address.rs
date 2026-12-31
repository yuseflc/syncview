//! Dirección del servidor e invitaciones.

use std::fmt;
use std::str::FromStr;

use protocol::{InvalidText, RoomCode};
use url::{Host, Url};

/// La dirección o la invitación no sirven.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum InvalidAddress {
    /// No es una dirección web.
    #[error("not a valid server address")]
    Malformed,
    /// Iría sin cifrar por Internet.
    #[error("the server must use https")]
    Insecure,
    /// No contiene un código de sala.
    #[error("not a valid invitation")]
    Code(#[from] InvalidText),
}

/// Servidor de sincronización.
///
/// Fuera del propio equipo y de la red local solo se admite `https`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress(Url);

impl ServerAddress {
    /// Dirección del WebSocket.
    #[must_use]
    pub fn websocket(&self) -> String {
        let scheme = if self.0.scheme() == "https" {
            "wss"
        } else {
            "ws"
        };
        format!("{scheme}://{}/ws", self.host())
    }

    /// Enlace para invitar a una sala.
    #[must_use]
    pub fn invitation(&self, code: &RoomCode) -> String {
        format!("{}://{}/j/{code}", self.0.scheme(), self.host())
    }

    /// Dominio o IP, con el puerto si no es el habitual.
    #[must_use]
    pub fn host(&self) -> String {
        let host = self.0.host_str().unwrap_or_default();
        self.0
            .port()
            .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"))
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://{}", self.0.scheme(), self.host())
    }
}

impl FromStr for ServerAddress {
    type Err = InvalidAddress;

    fn from_str(text: &str) -> Result<Self, InvalidAddress> {
        let text = text.trim();
        let has_scheme = text.contains("://");
        let parse = |scheme: &str| {
            let text = if has_scheme {
                text.to_owned()
            } else {
                format!("{scheme}://{text}")
            };
            Url::parse(&text).map_err(|_| InvalidAddress::Malformed)
        };
        let mut url = parse("https")?;
        let local = is_local(url.host().ok_or(InvalidAddress::Malformed)?);
        if local && !has_scheme {
            url = parse("http")?;
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(InvalidAddress::Malformed);
        }
        match url.scheme() {
            "https" => Ok(Self(url)),
            "http" if local => Ok(Self(url)),
            "http" => Err(InvalidAddress::Insecure),
            _ => Err(InvalidAddress::Malformed),
        }
    }
}

fn is_local(host: Host<&str>) -> bool {
    match host {
        Host::Domain(name) => name == "localhost",
        Host::Ipv4(ip) => ip.is_loopback() || ip.is_private(),
        Host::Ipv6(ip) => ip.is_loopback() || ip.is_unique_local(),
    }
}

/// Lo que alguien pega para entrar en una sala: un código o un enlace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    /// Sala.
    pub code: RoomCode,
    /// Servidor de la sala, si el enlace lo indica. Viene de otra persona: antes de usar uno
    /// distinto del configurado hay que preguntar.
    pub server: Option<ServerAddress>,
}

impl FromStr for Invitation {
    type Err = InvalidAddress;

    fn from_str(text: &str) -> Result<Self, InvalidAddress> {
        let text = text.trim();
        let Ok(url) = Url::parse(text) else {
            return Ok(Self {
                code: text.parse()?,
                server: None,
            });
        };
        let code = |prefix: &str| {
            let code = url.path().strip_prefix(prefix).unwrap_or_default();
            code.trim_end_matches('/').parse::<RoomCode>()
        };
        match url.scheme() {
            "syncview" if url.host_str() == Some("join") => {
                let server = url.query_pairs().find(|(key, _)| key == "server");
                Ok(Self {
                    code: code("/")?,
                    server: server.map(|(_, value)| value.parse()).transpose()?,
                })
            }
            "http" | "https" => Ok(Self {
                code: code("/j/")?,
                server: Some(url[..url::Position::BeforePath].parse()?),
            }),
            _ => Err(InvalidAddress::Malformed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(text: &str) -> Result<String, InvalidAddress> {
        text.parse::<ServerAddress>()
            .map(|server| server.to_string())
    }

    #[test]
    fn only_local_servers_may_be_unencrypted() {
        assert_eq!(
            server("sync.example.com"),
            Ok("https://sync.example.com".into())
        );
        assert_eq!(
            server("https://sync.example.com/x"),
            Ok("https://sync.example.com".into())
        );
        assert_eq!(server("127.0.0.1:8080"), Ok("http://127.0.0.1:8080".into()));
        assert_eq!(
            server("http://192.168.1.20:8080"),
            Ok("http://192.168.1.20:8080".into())
        );
        assert_eq!(
            server("http://sync.example.com"),
            Err(InvalidAddress::Insecure)
        );
        for bad in [
            "",
            "file:///c:/x",
            "https://",
            "https://a:b@example.com",
            "javascript://x",
        ] {
            assert_eq!(server(bad), Err(InvalidAddress::Malformed), "{bad}");
        }
    }

    #[test]
    fn addresses_are_derived_from_the_server() {
        let code = "ABCDE-12345".parse().unwrap();
        let server: ServerAddress = "https://sync.example.com".parse().unwrap();
        assert_eq!(server.websocket(), "wss://sync.example.com/ws");
        assert_eq!(
            server.invitation(&code),
            "https://sync.example.com/j/ABCDE-12345"
        );
        let local: ServerAddress = "127.0.0.1:8080".parse().unwrap();
        assert_eq!(local.websocket(), "ws://127.0.0.1:8080/ws");
    }

    #[test]
    fn every_kind_of_invitation_is_understood() {
        let code: RoomCode = "ABCDE-12345".parse().unwrap();
        let cases = [
            ("abcde12345", None),
            (" ABCDE-12345\n", None),
            (
                "https://sync.example.com/j/ABCDE-12345",
                Some("https://sync.example.com"),
            ),
            ("syncview://join/ABCDE-12345", None),
            ("syncview://join/ABCDE-12345/", None),
            (
                "syncview://join/ABCDE-12345?server=127.0.0.1:8080",
                Some("http://127.0.0.1:8080"),
            ),
        ];
        for (text, server) in cases {
            let invitation: Invitation = text.parse().unwrap();
            assert_eq!(invitation.code, code, "{text}");
            let found = invitation.server.map(|server| server.to_string());
            assert_eq!(found.as_deref(), server, "{text}");
        }
    }

    #[test]
    fn hostile_invitations_are_rejected() {
        for bad in [
            "",
            "syncview://run/ABCDE-12345",
            "syncview://join/ABCDE-12345?server=http://evil.example.com",
            "syncview://join/ABCDE-12345?server=file:///c:/",
            "https://sync.example.com/otra/ABCDE-12345",
            "file:///j/ABCDE-12345",
        ] {
            assert!(bad.parse::<Invitation>().is_err(), "{bad}");
        }
    }
}
