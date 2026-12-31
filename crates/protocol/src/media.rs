//! Qué se está viendo.

use std::net::IpAddr;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use url::{Host, Url};

const MAX_URL_BYTES: usize = 2048;
const MAX_FILE_NAME_CHARS: usize = 200;
/// Dirección de iroh en JSON: identificador, relés y direcciones IP.
const MAX_SOURCE_BYTES: usize = 3072;

/// El vídeo propuesto no se admite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum InvalidMedia {
    /// No es una dirección web completa.
    #[error("not a valid web address")]
    Malformed,
    /// No es `http` ni `https`.
    #[error("only http and https addresses are allowed")]
    Scheme,
    /// Lleva usuario o contraseña, que se repartirían a toda la sala.
    #[error("the address contains credentials")]
    Credentials,
    /// Apunta al propio equipo o a la red local.
    #[error("the address belongs to a private network")]
    PrivateHost,
    /// Supera el tamaño máximo.
    #[error("the address or file name is too long")]
    TooLong,
    /// El nombre de archivo está vacío o contiene una ruta.
    #[error("not a valid file name")]
    FileName,
}

/// Dirección web de un vídeo que ha propuesto otra persona.
///
/// Solo `http` y `https`, sin credenciales y fuera de la red local. Esto último impide que
/// alguien use la sala para que tu equipo haga peticiones a tu rúter o a otros programas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MediaUrl(Url);

impl MediaUrl {
    /// Dirección normalizada.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Dominio, para mostrarlo.
    #[must_use]
    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }

    /// Dominio y puerto por los que hay que preguntar al DNS, o `None` si es una IP.
    ///
    /// Un dominio público puede llevar a la red local, así que antes de abrirlo hay que
    /// comprobar sus direcciones con [`is_private_ip`].
    #[must_use]
    pub fn domain(&self) -> Option<(&str, u16)> {
        Some((self.0.domain()?, self.0.port_or_known_default()?))
    }
}

impl FromStr for MediaUrl {
    type Err = InvalidMedia;

    fn from_str(text: &str) -> Result<Self, InvalidMedia> {
        if text.len() > MAX_URL_BYTES {
            return Err(InvalidMedia::TooLong);
        }
        let url = Url::parse(text.trim()).map_err(|_| InvalidMedia::Malformed)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(InvalidMedia::Scheme);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(InvalidMedia::Credentials);
        }
        if is_private(&url.host().ok_or(InvalidMedia::Malformed)?) {
            return Err(InvalidMedia::PrivateHost);
        }
        Ok(Self(url))
    }
}

impl TryFrom<String> for MediaUrl {
    type Error = InvalidMedia;

    fn try_from(text: String) -> Result<Self, InvalidMedia> {
        text.parse()
    }
}

impl From<MediaUrl> for String {
    fn from(url: MediaUrl) -> Self {
        url.0.into()
    }
}

fn is_private(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => {
            let name = name.trim_end_matches('.');
            // Un nombre sin puntos solo existe en la red local.
            !name.contains('.')
                || [".localhost", ".local", ".internal", ".lan", ".home.arpa"]
                    .iter()
                    .any(|suffix| name.ends_with(suffix))
        }
        Host::Ipv4(ip) => is_private_ip(IpAddr::V4(*ip)),
        Host::Ipv6(ip) => is_private_ip(IpAddr::V6(*ip)),
    }
}

/// Indica si una IP es del propio equipo o de una red local.
#[must_use]
pub fn is_private_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_multicast()
                || a == 0
                // Rango compartido de operadores y redes privadas virtuales.
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
        }
    }
}

/// Datos públicos de un archivo local. Nunca incluyen su ruta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawFileInfo")]
pub struct FileInfo {
    name: String,
    size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    hash: Option<[u8; 32]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

#[derive(Deserialize)]
struct RawFileInfo {
    name: String,
    size: u64,
    #[serde(default)]
    hash: Option<[u8; 32]>,
    #[serde(default)]
    source: Option<String>,
}

impl FileInfo {
    /// Describe un archivo.
    ///
    /// `hash` es su BLAKE3 y puede faltar mientras se calcula. `source` es la dirección de
    /// iroh de quien lo transmite, si es que alguien lo hace.
    ///
    /// # Errors
    ///
    /// [`InvalidMedia::FileName`] si el nombre está vacío o parece una ruta y
    /// [`InvalidMedia::TooLong`] si algún campo excede su límite.
    pub fn new(
        name: String,
        size: u64,
        hash: Option<[u8; 32]>,
        source: Option<String>,
    ) -> Result<Self, InvalidMedia> {
        if name.trim().is_empty() || name.chars().any(|c| c.is_control() || "/\\:".contains(c)) {
            return Err(InvalidMedia::FileName);
        }
        if name.chars().count() > MAX_FILE_NAME_CHARS
            || source.as_ref().is_some_and(|s| s.len() > MAX_SOURCE_BYTES)
        {
            return Err(InvalidMedia::TooLong);
        }
        Ok(Self {
            name,
            size,
            hash,
            source,
        })
    }

    /// Nombre del archivo, sin ruta.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Tamaño en bytes.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }

    /// BLAKE3 del contenido, si ya se conoce.
    #[must_use]
    pub fn hash(&self) -> Option<&[u8; 32]> {
        self.hash.as_ref()
    }

    /// Dirección de quien transmite el archivo, si alguien lo hace.
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// Añade el hash cuando se termina de calcular.
    pub fn set_hash(&mut self, hash: [u8; 32]) {
        self.hash = Some(hash);
    }

    /// Publica la dirección de quien transmite el archivo, o la quita.
    ///
    /// # Errors
    ///
    /// [`InvalidMedia::TooLong`] si excede su límite.
    pub fn set_source(&mut self, source: Option<String>) -> Result<(), InvalidMedia> {
        if source
            .as_ref()
            .is_some_and(|source| source.len() > MAX_SOURCE_BYTES)
        {
            return Err(InvalidMedia::TooLong);
        }
        self.source = source;
        Ok(())
    }

    /// Quita la dirección de quien transmitía el archivo.
    pub fn withdraw_source(&mut self) {
        self.source = None;
    }
}

impl TryFrom<RawFileInfo> for FileInfo {
    type Error = InvalidMedia;

    fn try_from(raw: RawFileInfo) -> Result<Self, InvalidMedia> {
        Self::new(raw.name, raw.size, raw.hash, raw.source)
    }
}

/// Vídeo de la sala.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Media {
    /// Enlace directo o página compatible con yt-dlp.
    Url {
        /// Dirección.
        url: MediaUrl,
    },
    /// Archivo del que cada uno tiene su copia, o que transmite quien lo ha puesto.
    File(FileInfo),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_addresses_are_accepted() {
        for url in [
            "https://example.com/video.mp4?token=a%20b",
            "http://93.184.215.14/v.m3u8",
            "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
            "  https://example.com/v.mkv\n",
        ] {
            assert!(url.parse::<MediaUrl>().is_ok(), "{url}");
        }
    }

    #[test]
    fn dangerous_addresses_are_rejected() {
        use InvalidMedia::{Credentials, Malformed, PrivateHost, Scheme};
        let cases = [
            ("file:///C:/Windows/win.ini", Scheme),
            (r"\\attacker\share\v.mkv", Malformed),
            (r"C:\Users\ana\v.mkv", Scheme),
            ("ytdl://aqz-KE-bpKQ", Scheme),
            ("edl://video.mkv", Scheme),
            ("--script=evil.lua", Malformed),
            ("https://ana:secreto@example.com/v.mp4", Credentials),
            ("http://localhost:8080/", PrivateHost),
            ("http://LOCALHOST./", PrivateHost),
            ("http://router/", PrivateHost),
            ("http://nas.local/", PrivateHost),
            ("http://127.0.0.1/", PrivateHost),
            ("http://2130706433/", PrivateHost),
            ("http://0x7f.1/", PrivateHost),
            ("http://192.168.1.1/reboot", PrivateHost),
            ("http://169.254.169.254/latest/meta-data", PrivateHost),
            ("http://[::1]/", PrivateHost),
            ("http://[::ffff:192.168.1.1]/", PrivateHost),
            ("http://[fd00::1]/", PrivateHost),
        ];
        for (url, expected) in cases {
            assert_eq!(url.parse::<MediaUrl>(), Err(expected), "{url}");
        }
    }

    #[test]
    fn file_names_cannot_carry_a_path() {
        let file = |name: &str| FileInfo::new(name.to_owned(), 1, None, None);
        assert!(file("Película (2024) [1080p].mkv").is_ok());
        for bad in ["", " ", "../v.mkv", r"..\v.mkv", "C:v.mkv", "v\0.mkv"] {
            assert_eq!(file(bad), Err(InvalidMedia::FileName), "{bad:?}");
        }
        let json = r#"{"kind":"file","name":"..\\v.mkv","size":1}"#;
        assert!(serde_json::from_str::<Media>(json).is_err());
    }
}
