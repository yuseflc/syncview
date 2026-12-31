//! Comprueba que `interface/syncview.lua` tiene los mismos textos en todos los idiomas. A Lua, si
//! falta uno, no le importa hasta que toca dibujarlo.
#![allow(clippy::unwrap_used, reason = "un fallo aquí es un fallo de la prueba")]

/// Nombres de los textos de un idioma, en orden.
fn keys(script: &str, language: &str) -> Vec<String> {
    let opening = format!("\n    {language} = {{\n");
    let start = script.find(&opening).unwrap() + opening.len();
    let length = script[start..].find("\n    },\n").unwrap();
    let texts = &script[start..start + length];
    let ends = texts.match_indices(" = ").map(|(end, _)| end);
    let names = ends.map(|end| texts[..end].rsplit([' ', '\n']).next().unwrap());
    names.map(str::to_owned).collect()
}

#[test]
fn every_language_has_every_text() {
    let script = include_str!("../interface/syncview.lua").replace("\r\n", "\n");
    let english = keys(&script, "en");
    assert!(english.contains(&"only_host".to_owned()), "{english:?}");
    assert_eq!(keys(&script, "es"), english);
}
