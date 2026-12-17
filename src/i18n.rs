//! Zentrale Übersetzungen (Fluent) für das **egui-Frontend** von EspansoGUI.
//!
//! Die `.ftl`-Dateien liegen unter `i18n/{Sprache}/main.ftl` und werden
//! über `rust-embed` in das Binary eingebettet. Der Loader ist ein
//! `LazyLock`: er lädt beim ersten Zugriff die Fallback-Sprache und kann
//! zur Laufzeit umgestellt werden (`set_language`).
//!
//! Aufruf in der Oberfläche:
//!
//! ```ignore
//! fl!("action-save")
//! fl!("status-loaded", count = n.to_string())
//! ```
//!
//! Das Makro prüft Nachrichten-ID und Argumente bereits beim Kompilieren
//! gegen die Fallback-Datei (`i18n.toml`). Die Tauri-Web-Oberfläche nutzt
//! dieses Modul nicht.

use std::sync::LazyLock;

use i18n_embed::{fluent::FluentLanguageLoader, LanguageLoader};
use rust_embed::RustEmbed;
use unic_langid::LanguageIdentifier;

/// Muss mit `domain` in `i18n.toml` übereinstimmen.
const DOMAIN: &str = "main";

/// Vollständige Referenzsprache (alle Nachrichten müssen vorhanden sein).
pub const FALLBACK_LANGUAGE: &str = "de-DE";

/// Unterstützte Sprachen: (Sprachkennung, Anzeigename).
pub const LANGUAGES: &[(&str, &str)] = &[
    ("de-DE", "Deutsch"),
    ("en-US", "English"),
    ("fr-FR", "Français"),
    ("it-IT", "Italiano"),
];

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

/// Gemeinsamer Loader mit Interior Mutability.
pub static LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader = FluentLanguageLoader::new(
        DOMAIN,
        FALLBACK_LANGUAGE.parse().expect("Fallback-Sprachkennung"),
    );
    loader
        .load_languages(
            &Localizations,
            &[FALLBACK_LANGUAGE.parse().expect("Fallback-Sprachkennung")],
        )
        .expect("Fallback-Übersetzungen einbetten");
    loader.set_use_isolating(false);
    loader
});

pub fn current_language() -> String {
    LOADER.current_language().to_string()
}

pub fn language_name(language: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|(id, _)| *id == language)
        .map(|(_, name)| *name)
        .unwrap_or(LANGUAGES[0].1)
}

/// Systemsprache auf eine der unterstützten Sprachen abbilden.
pub fn detect_system_language() -> String {
    let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if locale.starts_with("de") {
        "de-DE"
    } else if locale.starts_with("en") {
        "en-US"
    } else if locale.starts_with("fr") {
        "fr-FR"
    } else if locale.starts_with("it") {
        "it-IT"
    } else {
        FALLBACK_LANGUAGE
    }
    .to_string()
}

/// Nächste Sprache im Kreislauf (für den Schnellumschalter).
pub fn next_language(current: &str) -> &'static str {
    let position = LANGUAGES.iter().position(|(id, _)| *id == current);
    let next = match position {
        Some(index) => (index + 1) % LANGUAGES.len(),
        None => 0,
    };
    LANGUAGES[next].0
}

/// Zwei-Buchstaben-Kürzel für den Sprachknopf (`DE`, `EN`, …).
pub fn language_code(language: &str) -> String {
    language.chars().take(2).flat_map(char::to_uppercase).collect()
}

/// Aktive Sprache umstellen; Fallback bleibt als Second Level geladen.
pub fn set_language(language: &str) -> Result<(), String> {
    let fallback: LanguageIdentifier = FALLBACK_LANGUAGE.parse().expect("Fallback-Sprachkennung");
    let requested: LanguageIdentifier = if language.trim().is_empty() {
        fallback.clone()
    } else {
        language
            .trim()
            .parse()
            .map_err(|error| format!("Ungültige Sprachkennung {language:?}: {error}"))?
    };

    let mut languages = vec![requested.clone()];
    if requested != fallback {
        languages.push(fallback);
    }
    LOADER
        .load_languages(&Localizations, &languages)
        .map_err(|error| error.to_string())?;
    LOADER.set_use_isolating(false);
    Ok(())
}

/// Kurzform für `i18n_embed_fl::fl!` mit dem gemeinsamen Loader.
#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {
        i18n_embed_fl::fl!($crate::i18n::LOADER, $message_id)
    };
    ($message_id:literal, $($args:tt)*) => {
        i18n_embed_fl::fl!($crate::i18n::LOADER, $message_id, $($args)*)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Der Loader ist global; die Tests dürfen ihn nicht gleichzeitig umstellen.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn switching_language_changes_messages_and_keeps_args() {
        let _guard = TEST_LOCK.lock().unwrap();
        set_language("de-DE").expect("Deutsch laden");
        assert_eq!(crate::fl!("action-save"), "Speichern");
        assert_eq!(
            crate::fl!("list-count", shown = "1", total = "2"),
            "1 von 2 Bausteinen"
        );

        set_language("en-US").expect("Englisch laden");
        assert_eq!(fl!("action-save"), "Save");
        assert_eq!(
            fl!("list-count", shown = "1", total = "2"),
            "1 of 2 snippets"
        );

        set_language("de-DE").expect("Deutsch wiederherstellen");
    }

    #[test]
    fn every_language_has_all_messages() {
        let _guard = TEST_LOCK.lock().unwrap();
        fn lang_id(id: &str) -> LanguageIdentifier {
            id.parse().expect("gültige Sprachkennung")
        }
        fn message_ids(language: &str) -> Vec<String> {
            LOADER.with_message_iter(&lang_id(language), |messages| {
                messages.map(|message| message.id.name.to_string()).collect()
            })
        }

        set_language(FALLBACK_LANGUAGE).expect("Fallback laden");
        let expected = message_ids(FALLBACK_LANGUAGE);
        assert!(!expected.is_empty(), "Fallback darf nicht leer sein");

        for (id, _) in LANGUAGES {
            set_language(id).unwrap_or_else(|error| panic!("{id}: {error}"));
            assert_eq!(
                message_ids(id),
                expected,
                "{id} hat nicht dieselben Nachrichten-IDs wie der Fallback"
            );
        }

        set_language(FALLBACK_LANGUAGE).expect("Deutsch wiederherstellen");
    }

    #[test]
    fn language_cycle_covers_all_supported_languages() {
        let _guard = TEST_LOCK.lock().unwrap();
        let mut current = FALLBACK_LANGUAGE.to_string();
        for (id, _) in LANGUAGES.iter().skip(1) {
            current = next_language(&current).to_string();
            assert_eq!(current, *id);
        }
        current = next_language(&current).to_string();
        assert_eq!(current, LANGUAGES[0].0);
        assert_eq!(language_code("fr-FR"), "FR");
        assert_eq!(language_code("it-IT"), "IT");
    }
}
