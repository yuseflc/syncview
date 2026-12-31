//! Textos que se escriben sobre el vídeo y salen de aquí. Los demás los pone
//! `crates/player/interface/syncview.lua`.

use player::Language;

/// Alguien ha pausado.
pub(crate) fn paused(name: &str, language: Language) -> String {
    match language {
        Language::English => format!("{name} paused"),
        Language::Spanish => format!("{name} ha pausado"),
    }
}

/// Alguien ha reanudado.
pub(crate) fn resumed(name: &str, language: Language) -> String {
    match language {
        Language::English => format!("{name} resumed"),
        Language::Spanish => format!("{name} ha reanudado"),
    }
}

/// Alguien ha saltado a otra posición.
pub(crate) fn jumped(name: &str, position: &str, language: Language) -> String {
    match language {
        Language::English => format!("{name} skipped to {position}"),
        Language::Spanish => format!("{name} ha saltado a {position}"),
    }
}

/// Se espera a alguien.
pub(crate) fn waiting(names: &[&str], language: Language) -> String {
    let names = list(names, language);
    match language {
        Language::English => format!("Waiting for {names}"),
        Language::Spanish => format!("Esperando a {names}"),
    }
}

/// Enumera nombres igual que `Intl.ListFormat` en la app.
fn list(names: &[&str], language: Language) -> String {
    let Some((last, before)) = names.split_last() else {
        return String::new();
    };
    if before.is_empty() {
        return (*last).to_owned();
    }
    let and = match language {
        Language::English if before.len() > 1 => ", and",
        Language::English => " and",
        Language::Spanish if sounds_like_i(last) => " e",
        Language::Spanish => " y",
    };
    format!("{}{and} {last}", before.join(", "))
}

/// Delante de estos nombres, «y» pasa a «e»: Ana e Inés, Ana e Hilario, pero Ana y Hielo.
fn sounds_like_i(name: &str) -> bool {
    let name = name.to_lowercase();
    let rest = name.strip_prefix('h').unwrap_or(&name);
    let mut letters = rest.chars();
    let starts = matches!(letters.next(), Some('i' | 'í'));
    let diphthong = rest.len() < name.len() && matches!(letters.next(), Some('a' | 'e'));
    starts && !diphthong
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_listed_as_each_language_does() {
        let english = |names: &[&str]| waiting(names, Language::English);
        assert_eq!(english(&["Ana"]), "Waiting for Ana");
        assert_eq!(english(&["Ana", "Luis"]), "Waiting for Ana and Luis");
        assert_eq!(
            english(&["Ana", "Luis", "Inés"]),
            "Waiting for Ana, Luis, and Inés"
        );

        let spanish = |names: &[&str]| waiting(names, Language::Spanish);
        assert_eq!(spanish(&["Ana"]), "Esperando a Ana");
        assert_eq!(spanish(&["Ana", "Luis"]), "Esperando a Ana y Luis");
        assert_eq!(
            spanish(&["Ana", "Luis", "Inés"]),
            "Esperando a Ana, Luis e Inés"
        );
        assert_eq!(spanish(&["Ana", "Hilario"]), "Esperando a Ana e Hilario");
        assert_eq!(spanish(&["Ana", "Hielo"]), "Esperando a Ana y Hielo");
        assert_eq!(spanish(&["Ana", "Hugo"]), "Esperando a Ana y Hugo");
    }
}
