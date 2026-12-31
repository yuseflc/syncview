//! Lo que la app recuerda entre un uso y otro.

use std::fs;
use std::io;
use std::path::Path;

use client::{InvalidAddress, ServerAddress};
use player::Language;
use protocol::Name;
use serde::{Deserialize, Serialize};

use crate::theme::ThemeChoice;

const FILE: &str = "preferences.json";
/// Servidor si el usuario no ha elegido otro. Se fija al compilar.
const DEFAULT_SERVER: &str = match option_env!("SYNCVIEW_SERVER") {
    Some(server) => server,
    None => "http://127.0.0.1:8080",
};

/// Preferencias del usuario.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Último nombre usado.
    pub name: Option<Name>,
    /// Modo claro u oscuro.
    pub theme: ThemeChoice,
    /// Idioma. Inglés mientras no se elija otro, sea cual sea el de Windows.
    pub language: Language,
    /// Servidor elegido, si no es el de fábrica.
    server: Option<String>,
}

impl Preferences {
    /// Lee las preferencias. Si faltan o están dañadas se empieza de cero.
    pub fn load(folder: &Path) -> Self {
        let text = match fs::read_to_string(folder.join(FILE)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                tracing::warn!(%error, "could not read the preferences");
                return Self::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|error| {
            tracing::warn!(%error, "the preferences are damaged");
            Self::default()
        })
    }

    /// Guarda las preferencias.
    ///
    /// # Errors
    ///
    /// Falla si no se puede escribir en la carpeta.
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        // Se cambia el archivo de una vez para que un corte de luz no lo deje a medias.
        let temporary = folder.join("preferences.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temporary, folder.join(FILE))
    }

    /// Servidor que se usa al crear salas y al entrar con un código.
    ///
    /// # Errors
    ///
    /// Falla si alguien ha editado el archivo a mano con una dirección que no vale.
    pub fn server(&self) -> Result<ServerAddress, InvalidAddress> {
        self.server.as_deref().unwrap_or(DEFAULT_SERVER).parse()
    }

    /// Cambia el servidor.
    pub fn set_server(&mut self, server: &ServerAddress) {
        self.server = Some(server.to_string()).filter(|server| server != DEFAULT_SERVER);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "un fallo aquí es un fallo de la prueba")]

    use super::*;

    #[test]
    fn preferences_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("syncview-test-{}", std::process::id()));
        assert_eq!(Preferences::load(&folder), Preferences::default());

        let mut preferences = Preferences {
            name: Some("Ana".parse().unwrap()),
            theme: ThemeChoice::Dark,
            language: Language::Spanish,
            ..Preferences::default()
        };
        preferences.set_server(&"sync.example.com".parse().unwrap());
        preferences.save(&folder).unwrap();
        preferences.save(&folder).unwrap();
        assert_eq!(Preferences::load(&folder), preferences);
        let server = preferences.server().unwrap();
        assert_eq!(server.to_string(), "https://sync.example.com");

        fs::write(folder.join(FILE), "{").unwrap();
        assert_eq!(Preferences::load(&folder), Preferences::default());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn preferences_without_a_language_are_still_valid() {
        let old = r#"{ "name": "Ana", "theme": "dark", "server": "https://sync.example.com" }"#;
        let preferences: Preferences = serde_json::from_str(old).unwrap();
        assert_eq!(preferences.name, Some("Ana".parse().unwrap()));
        assert_eq!(preferences.theme, ThemeChoice::Dark);
        assert_eq!(preferences.language, Language::English);
    }

    #[test]
    fn the_default_server_is_valid_and_is_not_stored() {
        let mut preferences = Preferences::default();
        let server = preferences.server().unwrap();
        preferences.set_server(&server);
        assert_eq!(preferences, Preferences::default());
    }
}
