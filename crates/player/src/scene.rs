//! Lo que la ventana del vídeo sabe de la sala. Lo dibuja `interface/syncview.lua`.

use serde::{Deserialize, Serialize};

/// Colores de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Paneles blancos.
    Light,
    /// Paneles oscuros.
    Dark,
}

/// Idioma de los textos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// Inglés.
    #[default]
    #[serde(rename = "en")]
    English,
    /// Español.
    #[serde(rename = "es")]
    Spanish,
}

/// Qué se ve cuando no hay imagen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    /// No hay vídeo puesto.
    Idle,
    /// Falta elegir la copia del archivo.
    NeedsFile,
    /// Abriendo el vídeo o esperando datos.
    Loading,
    /// El vídeo se ve.
    Ready,
    /// No se ha podido abrir.
    Failed,
}

/// Cara que pone un miembro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    /// Nada que destacar.
    Calm,
    /// Ha dicho que está listo.
    Happy,
    /// Se le está cargando el vídeo.
    Waiting,
    /// Sin conexión.
    Asleep,
    /// Tiene un problema con el vídeo.
    Upset,
}

/// Un miembro de la sala.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Face {
    /// Nombre. De él sale la forma de la cara.
    pub name: String,
    /// Gesto.
    pub mood: Mood,
}

/// Todo lo que se dibuja alrededor del vídeo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Scene {
    /// Colores.
    pub theme: Theme,
    /// Idioma.
    pub language: Language,
    /// Situación del vídeo en este equipo.
    pub state: Screen,
    /// Este usuario puede pausar y saltar.
    pub can_control: bool,
    /// Nombre de quien controla la sala.
    pub host: String,
    /// A quién se espera, o vacío.
    pub waiting: String,
    /// Quién está en la sala.
    pub members: Vec<Face>,
}
