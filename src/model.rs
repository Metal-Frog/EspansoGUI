//! Datenlogik für die Espanso-GUI.
//!
//! Die Match-Dateien sind ganz normales YAML unter
//! `%APPDATA%\espanso\match\*.yml`. Diese Modul liest und schreibt sie
//! strukturiert über `serde_yaml::Value`. Dadurch bleiben unbekannte
//! Schlüssel (insbesondere `vars` für Formulare/Datum/Skripte) erhalten:
//! beim Bearbeiten werden nur die bekannten Kernfelder angefasst.
//!
//! Vor jedem Schreiben wird das Ergebnis erneut validiert, die bisherige
//! Datei nach `gui-backups` kopiert und die neue Datei über eine temporäre
//! Datei geschrieben. Die eigentliche Auslösung macht Espanso selbst.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

pub const APP_NAME: &str = "TextbausteineGUI";
pub const CONFIG_DIR_ENV: &str = "TEXTBAUSTEINE_CONFIG_DIR";

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// DTOs – werden an das Frontend serialisiert
// ---------------------------------------------------------------------------

/// Eingabe aus der GUI (nur die Felder, die die GUI bearbeitet).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetInput {
    pub triggers: Vec<String>,
    pub replace: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub word: bool,
    #[serde(default)]
    pub regex: bool,
}

/// Anzeige-Daten eines Bausteins.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetDto {
    pub triggers: Vec<String>,
    pub trigger: String,
    pub replace: String,
    pub label: String,
    pub word: bool,
    pub regex: bool,
    pub has_vars: bool,
    pub var_types: Vec<String>,
    pub preview: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetRecordDto {
    pub file: String,
    pub file_name: String,
    pub index: usize,
    pub snippet: SnippetDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateDto {
    pub trigger: String,
    pub places: Vec<String>,
}

// ---------------------------------------------------------------------------
// Pfade
// ---------------------------------------------------------------------------

pub fn resolve_config_dir() -> PathBuf {
    if let Ok(value) = std::env::var(CONFIG_DIR_ENV) {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }

    let settings = load_settings();
    if let Some(saved) = settings.get("config_dir") {
        if !saved.trim().is_empty() {
            return PathBuf::from(saved);
        }
    }

    default_espanso_config_dir()
}

pub fn default_espanso_config_dir() -> PathBuf {
    if let Ok(value) = std::env::var(CONFIG_DIR_ENV) {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }

    let appdata = std::env::var("APPDATA").unwrap_or_default();
    if !appdata.trim().is_empty() {
        return PathBuf::from(appdata).join("espanso");
    }

    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("AppData/Roaming/espanso")
}

/// Pfad der GUI-Einstellungen.
///
/// Bewusst unter `%LOCALAPPDATA%` und **nicht** im Espanso-Configordner:
/// So bleiben GUI-Einstellungen (z. B. das Theme) getrennt von den
/// Bausteinen, die der Nutzer über Nextcloud synchronisieren möchte.
pub fn settings_path() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let base = if local.trim().is_empty() {
        // Fallback, falls LOCALAPPDATA einmal nicht gesetzt sein sollte.
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join("AppData/Local")
    } else {
        PathBuf::from(local)
    };
    base.join(APP_NAME).join("settings.json")
}

/// Liest alle gespeicherten Einstellungen.
///
/// Bei einer beschädigten oder noch nicht vorhandenen Datei geben wir
/// leere Einstellungen zurück: Die GUI muss auch beim ersten Start oder
/// nach einem manuellen Eingriff in die Datei funktionieren.
pub fn load_settings() -> HashMap<String, String> {
    let path = settings_path();
    let Ok(text) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Schreibt alle Einstellungen als lesbares JSON zurück.
///
/// Der Ordner wird bei Bedarf angelegt; vorhandene Einstellungen bleiben
/// erhalten, weil der Aufrufer die geladene Map verändert und komplett
/// zurückgibt.
pub fn save_settings(settings: &HashMap<String, String>) -> Result<(), String> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Einstellungsordner: {e}"))?;
    }

    // `WriteIndented` analog: humans can read and edit the file.
    let text = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Einstellungen serialisieren: {e}"))?;
    fs::write(path, text).map_err(|e| format!("Einstellungen schreiben: {e}"))
}

/// Merkt sich den vom Nutzer gewählten Espanso-Konfigurationsordner.
pub fn save_config_dir(config_dir: &Path) -> Result<(), String> {
    let mut settings = load_settings();
    settings.insert(
        "config_dir".to_string(),
        config_dir.to_string_lossy().to_string(),
    );
    save_settings(&settings)
}

pub fn match_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("match")
}

pub fn backup_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("gui-backups")
}

pub fn list_match_files(config_dir: &Path) -> Vec<PathBuf> {
    let dir = match_dir(config_dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && matches!(
                    p.extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase()
                        .as_str(),
                    "yml" | "yaml"
                )
        })
        .collect();

    files.sort_by(|a, b| {
        let a_base = a
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        let b_base = b
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        let a_rank = if a_base == "base.yml" { 0 } else { 1 };
        let b_rank = if b_base == "base.yml" { 0 } else { 1 };
        a_rank.cmp(&b_rank).then_with(|| a_base.cmp(&b_base))
    });
    files
}

// ---------------------------------------------------------------------------
// YAML
// ---------------------------------------------------------------------------

fn string_key(key: &str) -> Value {
    Value::String(key.to_string())
}

fn empty_doc() -> Value {
    let mut root = Mapping::new();
    root.insert(string_key("matches"), Value::Sequence(Vec::new()));
    Value::Mapping(root)
}

fn normalize_doc(value: Value) -> Result<Value, String> {
    match value {
        Value::Null => Ok(empty_doc()),
        Value::Mapping(mut root) => {
            match root.get(&string_key("matches")) {
                None | Some(Value::Null) => {
                    root.insert(string_key("matches"), Value::Sequence(Vec::new()));
                }
                Some(Value::Sequence(_)) => {}
                Some(_) => return Err("`matches` muss eine Liste sein.".to_string()),
            }
            Ok(Value::Mapping(root))
        }
        _ => Err("Das oberste YAML-Element muss eine Map sein (z. B. `matches:`).".to_string()),
    }
}

fn load_doc(path: &Path) -> Result<Value, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("datei.yml");
    if !path.exists() {
        return Ok(empty_doc());
    }
    if fs::metadata(path).map(|m| m.len() == 0).unwrap_or(false) {
        return Ok(empty_doc());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
    let value: Value =
        serde_yaml::from_str(&text).map_err(|e| format!("{name}: YAML ist ungültig: {e}"))?;
    normalize_doc(value).map_err(|e| format!("{name}: {e}"))
}

pub fn validate_yaml_text(text: &str, source: &str) -> Result<(), String> {
    let value: Value =
        serde_yaml::from_str(text).map_err(|e| format!("{source}: YAML ist ungültig: {e}"))?;
    if value.is_null() {
        return Ok(());
    }
    let root = value.as_mapping().ok_or_else(|| {
        format!("{source}: oberstes YAML-Element muss eine Map sein (z. B. `matches:`)")
    })?;

    if let Some(matches) = root.get(&string_key("matches")) {
        if matches.is_null() {
            return Ok(());
        }
        let sequence = matches
            .as_sequence()
            .ok_or_else(|| format!("{source}: `matches` muss eine Liste sein"))?;
        for (i, entry) in sequence.iter().enumerate() {
            let map = entry.as_mapping().ok_or_else(|| {
                format!("{source}: Eintrag #{} in `matches` ist keine Map", i + 1)
            })?;
            let triggers = extract_triggers(map);
            if triggers.is_empty() {
                return Err(format!(
                    "{source}: Eintrag #{} hat weder `trigger` noch `triggers`",
                    i + 1
                ));
            }
            if !map.contains_key(&string_key("replace")) {
                return Err(format!(
                    "{source}: Eintrag #{} ({}) hat kein `replace`",
                    i + 1,
                    triggers[0]
                ));
            }
        }
    }
    Ok(())
}

fn normalize_newlines(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n");
    if normalized.ends_with('\n') {
        normalized
    } else {
        normalized + "\n"
    }
}

fn make_backup(path: &Path, config_dir: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let dir = backup_dir(config_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Backup-Ordner: {e}"))?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("base");
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("yml");
    let stamp = Local::now().format("%Y%m%d-%H%M%S-%3f");
    let target = dir.join(format!("{stem}-{stamp}.{extension}"));
    fs::copy(path, target).map_err(|e| format!("Backup: {e}"))?;
    Ok(())
}

fn atomic_write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Ordner: {e}"))?;
    }
    let temp = path.with_extension(format!(
        "tmp-{}",
        Local::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    fs::write(&temp, normalize_newlines(text)).map_err(|e| format!("Schreiben: {e}"))?;
    fs::copy(&temp, path).map_err(|e| format!("Ersetzen: {e}"))?;
    let _ = fs::remove_file(&temp);
    Ok(())
}

fn save_doc(path: &Path, doc: &Value, config_dir: &Path) -> Result<(), String> {
    let text = serde_yaml::to_string(doc).map_err(|e| format!("YAML serialisieren: {e}"))?;
    validate_yaml_text(
        &text,
        &path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("datei.yml"),
    )?;
    make_backup(path, config_dir)?;
    atomic_write(path, &text)
}

pub fn create_match_file(path: &Path, config_dir: &Path) -> Result<(), String> {
    if path.exists() {
        return Err(format!(
            "Datei existiert bereits: {}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        ));
    }
    save_doc(path, &empty_doc(), config_dir)
}

/// Löscht eine Match-Datei – nach vorherigem Backup.
///
/// Die GUI muss vorher ausdrücklich nachfragen; diese Funktion prüft
/// zusätzlich, dass die Datei wirklich im Match-Ordner liegt. Damit kann
/// ein manipulierter IPC-Aufruf keine beliebige Datei löschen.
pub fn delete_match_file(path: &Path, config_dir: &Path) -> Result<(), String> {
    let base = match_dir(config_dir);
    let canonical_base = fs::canonicalize(&base).unwrap_or_else(|_| base.clone());
    let canonical_path =
        fs::canonicalize(path).map_err(|error| format!("Datei nicht gefunden: {error}"))?;
    if !canonical_path.starts_with(&canonical_base) {
        return Err("Die Datei liegt außerhalb des Espanso-Match-Ordners.".to_string());
    }

    // Vor dem Löschen immer eine Sicherung anlegen – genau wie beim
    // Überschreiben eines Bausteins.
    make_backup(path, config_dir)?;
    fs::remove_file(path).map_err(|error| format!("Datei löschen: {error}"))
}

pub fn save_yaml_text(path: &Path, text: &str, config_dir: &Path) -> Result<(), String> {
    validate_yaml_text(
        text,
        &path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("datei.yml"),
    )?;
    make_backup(path, config_dir)?;
    atomic_write(path, text)
}

pub fn read_yaml_text(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Ok("matches: []\n".to_string());
    }
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// Bausteine lesen / schreiben
// ---------------------------------------------------------------------------

fn extract_triggers(mapping: &Mapping) -> Vec<String> {
    let mut triggers = Vec::new();
    if let Some(value) = mapping.get(&string_key("trigger")) {
        push_trigger_values(value, &mut triggers);
    }
    if let Some(value) = mapping.get(&string_key("triggers")) {
        push_trigger_values(value, &mut triggers);
    }
    triggers
}

fn push_trigger_values(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Number(number) => out.push(number.to_string()),
        Value::Sequence(sequence) => {
            for item in sequence {
                match item {
                    Value::String(text) => out.push(text.clone()),
                    Value::Number(number) => out.push(number.to_string()),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn get_string(mapping: &Mapping, key: &str) -> String {
    match mapping.get(&string_key(key)) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    }
}

fn get_bool(mapping: &Mapping, key: &str) -> bool {
    match mapping.get(&string_key(key)) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => {
            matches!(text.to_lowercase().as_str(), "true" | "yes" | "on" | "1")
        }
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0) != 0,
        _ => false,
    }
}

fn snippet_from_value(node: &Value) -> SnippetDto {
    let Some(mapping) = node.as_mapping() else {
        return SnippetDto::default();
    };

    let triggers = extract_triggers(mapping);
    let mut var_types = Vec::new();
    let mut has_vars = false;
    if let Some(Value::Sequence(vars)) = mapping.get(&string_key("vars")) {
        has_vars = !vars.is_empty();
        for var in vars {
            if let Some(var_map) = var.as_mapping() {
                let kind = get_string(var_map, "type");
                if !kind.is_empty() {
                    var_types.push(kind);
                }
            }
        }
    } else if mapping.contains_key(&string_key("vars")) {
        has_vars = true;
    }

    let kind = if !has_vars {
        "Text".to_string()
    } else if var_types.is_empty() {
        "Variablen".to_string()
    } else {
        let mut kinds = Vec::new();
        for var_type in &var_types {
            let label = match var_type.as_str() {
                "form" | "input" => "Formular",
                "date" => "Datum",
                "shell" => "Shell",
                "choice" => "Auswahl",
                "script" => "Skript",
                other => other,
            };
            if !kinds.contains(&label.to_string()) {
                kinds.push(label.to_string());
            }
        }
        kinds.join(" + ")
    };

    let replace = get_string(mapping, "replace");
    let condensed = replace.split_whitespace().collect::<Vec<_>>().join(" ");
    let preview = if condensed.chars().count() > 80 {
        format!("{}…", condensed.chars().take(80).collect::<String>())
    } else {
        condensed
    };

    SnippetDto {
        trigger: triggers.first().cloned().unwrap_or_default(),
        triggers,
        replace,
        label: get_string(mapping, "label"),
        word: get_bool(mapping, "word"),
        regex: get_bool(mapping, "regex"),
        has_vars,
        var_types,
        preview,
        kind,
    }
}

pub fn list_records_in_file(path: &Path) -> Result<Vec<SnippetRecordDto>, String> {
    let doc = load_doc(path)?;
    let matches = doc
        .as_mapping()
        .and_then(|m| m.get(&string_key("matches")))
        .and_then(Value::as_sequence)
        .ok_or_else(|| {
            "Eintrag kann nicht gelesen werden: `matches` fehlt oder ist keine Liste.".to_string()
        })?;

    let file = path.to_string_lossy().to_string();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    Ok(matches
        .iter()
        .enumerate()
        .map(|(index, node)| SnippetRecordDto {
            file: file.clone(),
            file_name: file_name.clone(),
            index,
            snippet: snippet_from_value(node),
        })
        .collect())
}

pub fn list_all_records(config_dir: &Path) -> (Vec<SnippetRecordDto>, Vec<String>) {
    let mut records = Vec::new();
    let mut errors = Vec::new();
    for path in list_match_files(config_dir) {
        match list_records_in_file(&path) {
            Ok(mut found) => records.append(&mut found),
            Err(error) => errors.push(error),
        }
    }
    (records, errors)
}

pub fn find_duplicates(config_dir: &Path) -> Vec<DuplicateDto> {
    let (records, _) = list_all_records(config_dir);
    let mut seen: HashMap<String, Vec<String>> = HashMap::new();
    for record in records {
        for trigger in record.snippet.triggers {
            seen.entry(trigger)
                .or_default()
                .push(record.file_name.clone());
        }
    }
    let mut duplicates: Vec<DuplicateDto> = seen
        .into_iter()
        .filter(|(_, places)| places.len() > 1)
        .map(|(trigger, places)| DuplicateDto { trigger, places })
        .collect();
    duplicates.sort_by(|a, b| a.trigger.cmp(&b.trigger));
    duplicates
}

/// Fügt einen neuen Baustein hinzu (index = None) oder ersetzt die Kernfelder
/// eines vorhandenen Eintrags. Unbekannte Schlüssel und `vars` bleiben
/// unangetastet, weil nur bekannte Keys im bestehenden Mapping geändert
/// werden. Gibt den Index des gespeicherten Eintrags zurück.
pub fn upsert_snippet(
    path: &Path,
    input: &SnippetInput,
    index: Option<usize>,
    config_dir: &Path,
) -> Result<usize, String> {
    let triggers: Vec<String> = input
        .triggers
        .iter()
        .map(|t| t.trim().to_string())
        .collect();
    if triggers.is_empty() || triggers.iter().all(String::is_empty) {
        return Err("Bitte mindestens einen Trigger angeben (z. B. ;sig).".to_string());
    }
    for trigger in &triggers {
        if trigger.chars().any(char::is_whitespace) {
            return Err(format!(
                "Trigger „{trigger}“ enthält ein Leerzeichen — das geht bei Espanso nicht (außer Regex)."
            ));
        }
    }

    let mut doc = load_doc(path)?;
    let root = doc
        .as_mapping_mut()
        .ok_or_else(|| "Das oberste YAML-Element ist keine Map.".to_string())?;
    let matches = root
        .get_mut(&string_key("matches"))
        .and_then(Value::as_sequence_mut)
        .ok_or_else(|| "`matches` ist keine Liste.".to_string())?;

    let saved_index;
    match index {
        None => {
            let mut entry = Mapping::new();
            apply_snippet(&mut entry, input, &triggers);
            matches.push(Value::Mapping(entry));
            saved_index = matches.len() - 1;
        }
        Some(index) => {
            if index >= matches.len() {
                return Err(format!(
                    "Eintrag #{} existiert in {} nicht mehr.",
                    index + 1,
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
                ));
            }
            let entry = matches
                .get_mut(index)
                .and_then(Value::as_mapping_mut)
                .ok_or_else(|| format!("Eintrag #{} ist keine YAML-Map.", index + 1))?;
            apply_snippet(entry, input, &triggers);
            saved_index = index;
        }
    }

    save_doc(path, &doc, config_dir)?;
    Ok(saved_index)
}

fn apply_snippet(entry: &mut Mapping, input: &SnippetInput, triggers: &[String]) {
    entry.remove(&string_key("trigger"));
    entry.remove(&string_key("triggers"));

    if triggers.len() == 1 {
        entry.insert(string_key("trigger"), Value::String(triggers[0].clone()));
    } else if triggers.len() > 1 {
        entry.insert(
            string_key("triggers"),
            Value::Sequence(triggers.iter().map(|t| Value::String(t.clone())).collect()),
        );
    }

    if !input.label.trim().is_empty() {
        entry.insert(string_key("label"), Value::String(input.label.clone()));
    } else {
        entry.remove(&string_key("label"));
    }

    entry.insert(string_key("replace"), Value::String(input.replace.clone()));

    if input.word {
        entry.insert(string_key("word"), Value::Bool(true));
    } else {
        entry.remove(&string_key("word"));
    }

    if input.regex {
        entry.insert(string_key("regex"), Value::Bool(true));
    } else {
        entry.remove(&string_key("regex"));
    }
}

pub fn delete_snippet(path: &Path, index: usize, config_dir: &Path) -> Result<(), String> {
    let mut doc = load_doc(path)?;
    let matches = doc
        .as_mapping_mut()
        .and_then(|m| m.get_mut(&string_key("matches")))
        .and_then(Value::as_sequence_mut)
        .ok_or_else(|| "`matches` ist keine Liste.".to_string())?;
    if index >= matches.len() {
        return Err(format!("Eintrag #{} existiert nicht mehr.", index + 1));
    }
    matches.remove(index);
    save_doc(path, &doc, config_dir)
}

// ---------------------------------------------------------------------------
// Espanso
// ---------------------------------------------------------------------------

pub fn find_espanso() -> Option<PathBuf> {
    // Espanso 2.x installiert unter Windows `espansod.exe` (mit einem
    // `espanso.cmd`-Shim), ältere Versionen bzw. andere Installer liefern
    // `espanso.exe`. Beides wird unterstützt.
    let executables = ["espanso.exe", "espansod.exe"];

    if let Ok(path_env) = std::env::var("PATH") {
        for directory in path_env.split(';') {
            let trimmed = directory.trim().trim_matches('"');
            if trimmed.is_empty() {
                continue;
            }
            for name in executables {
                let candidate = Path::new(trimmed).join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let winget = Path::new(&local).join("Microsoft/WinGet/Packages");
        if let Ok(entries) = fs::read_dir(winget) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("Espanso.Espanso_") {
                    for exe in executables {
                        candidates.push(entry.path().join(exe));
                    }
                }
            }
        }
        for exe in executables {
            candidates.push(Path::new(&local).join("Programs/Espanso").join(exe));
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        for exe in executables {
            candidates.push(
                Path::new(&home)
                    .join("scoop/apps/espanso/current")
                    .join(exe),
            );
        }
    }
    for exe in executables {
        candidates.push(Path::new(r"C:\ProgramData\chocolatey\bin").join(exe));
    }

    candidates.into_iter().find(|path| path.is_file())
}

pub fn run_espanso(args: &[&str]) -> Result<String, String> {
    let exe = find_espanso().ok_or_else(|| {
        "espanso wurde nicht gefunden. Installieren: winget install Espanso.Espanso".to_string()
    })?;
    let mut command = Command::new(exe);
    command.args(args);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let output = command
        .output()
        .map_err(|e| format!("Aufruf von espanso {} fehlgeschlagen: {e}", args.join(" ")))?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let text = text.trim().to_string();

    if output.status.success() {
        Ok(if text.is_empty() {
            "OK".to_string()
        } else {
            text
        })
    } else {
        Err(if text.is_empty() {
            format!("Exit-Code {}", output.status.code().unwrap_or(-1))
        } else {
            text
        })
    }
}

pub fn open_folder(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("{e}"))?;
    Command::new("explorer.exe")
        .arg(folder)
        .spawn()
        .map_err(|e| format!("Ordner öffnen: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("espanso-gui-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("match")).unwrap();
        dir
    }

    fn input(triggers: &[&str], replace: &str) -> SnippetInput {
        SnippetInput {
            triggers: triggers.iter().map(|t| t.to_string()).collect(),
            replace: replace.to_string(),
            label: String::new(),
            word: false,
            regex: false,
        }
    }

    #[test]
    fn multiline_umlauts_and_triggers_roundtrip() {
        let config = temp_config("multiline");
        let path = config.join("match/base.yml");
        let text = "Mit freundlichen Grüßen\nMax Mustermann\nMusterstraße 1 · 12345 Musterstadt";
        upsert_snippet(&path, &input(&[";sig", ";signatur"], text), None, &config).unwrap();

        let written = fs::read_to_string(&path).unwrap();
        println!("--- geschriebene YAML ---\n{written}------------------------");
        let records = list_records_in_file(&path).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].snippet.triggers, vec![";sig", ";signatur"]);
        assert_eq!(records[0].snippet.replace, text);

        // Beim Bearbeiten darf sich der Inhalt nicht verändern.
        upsert_snippet(
            &path,
            &input(&[";sig", ";signatur"], text),
            Some(0),
            &config,
        )
        .unwrap();
        let records = list_records_in_file(&path).unwrap();
        assert_eq!(records[0].snippet.replace, text);
    }

    #[test]
    fn vars_and_unknown_keys_survive_edit() {
        let config = temp_config("vars");
        let path = config.join("match/base.yml");
        fs::write(
            &path,
            "# Kommentar bleibt erhalten (gegebenenfalls neu geschrieben)\n\
             matches:\n\
             \x20 - trigger: ;datum\n\
             \x20   replace: '{{date}}'\n\
             \x20   label: Datum\n\
             \x20   vars:\n\
             \x20     - name: date\n\
             \x20       type: date\n\
             \x20       params:\n\
             \x20         format: '%d.%m.%Y'\n\
             \x20   unknown_key: bleibt\n",
        )
        .unwrap();

        let records = list_records_in_file(&path).unwrap();
        assert!(records[0].snippet.has_vars);
        assert_eq!(records[0].snippet.var_types, vec!["date"]);
        assert_eq!(records[0].snippet.kind, "Datum");

        let mut changed = input(&[";datum"], "{{date}}");
        changed.label = "Heutiges Datum".to_string();
        upsert_snippet(&path, &changed, Some(0), &config).unwrap();

        let written = fs::read_to_string(&path).unwrap();
        println!("--- nach Bearbeitung ---\n{written}--------------------------");
        assert!(
            written.contains("type: date"),
            "vars wurden gelöscht: {written}"
        );
        assert!(
            written.contains("format: '%d.%m.%Y'"),
            "Parameter wurden gelöscht: {written}"
        );
        assert!(
            written.contains("unknown_key: bleibt"),
            "unbekannter Key wurde gelöscht: {written}"
        );
        assert!(written.contains("Heutiges Datum"));

        let records = list_records_in_file(&path).unwrap();
        assert!(records[0].snippet.has_vars);
        assert_eq!(records[0].snippet.label, "Heutiges Datum");
    }

    #[test]
    fn backups_are_created_before_write() {
        let config = temp_config("backup");
        let path = config.join("match/base.yml");
        upsert_snippet(&path, &input(&[";a"], "A"), None, &config).unwrap();
        upsert_snippet(&path, &input(&[";b"], "B"), Some(0), &config).unwrap();
        let backups: Vec<_> = fs::read_dir(config.join("gui-backups"))
            .unwrap()
            .flatten()
            .collect();
        assert!(!backups.is_empty(), "es wurde kein Backup angelegt");
    }

    #[test]
    fn duplicates_are_detected_across_files() {
        let config = temp_config("duplicates");
        upsert_snippet(
            &config.join("match/base.yml"),
            &input(&[";sig"], "In base"),
            None,
            &config,
        )
        .unwrap();
        upsert_snippet(
            &config.join("match/arbeit.yml"),
            &input(&[";sig", ";telefon"], "In arbeit"),
            None,
            &config,
        )
        .unwrap();
        let duplicates = find_duplicates(&config);
        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].trigger, ";sig");
        assert_eq!(duplicates[0].places.len(), 2);
    }

    #[test]
    fn deleting_a_match_file_leaves_a_backup() {
        let config = temp_config("delete_file");
        let first = config.join("match/base.yml");
        let second = config.join("match/arbeit.yml");
        create_match_file(&first, &config).unwrap();
        create_match_file(&second, &config).unwrap();

        delete_match_file(&second, &config).unwrap();

        assert!(!second.exists(), "Datei wurde nicht gelöscht");
        assert!(first.exists(), "falsche Datei wurde gelöscht");
        let backups: Vec<_> = fs::read_dir(config.join("gui-backups"))
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("arbeit-"))
            .collect();
        assert!(!backups.is_empty(), "kein Backup der gelöschten Datei");
    }

    #[test]
    fn invalid_yaml_is_rejected() {
        assert!(validate_yaml_text("matches: [", "test.yml").is_err());
        assert!(validate_yaml_text("matches:\n  - replace: x\n", "test.yml").is_err());
        assert!(validate_yaml_text("matches:\n  - trigger: ;x\n", "test.yml").is_err());
        assert!(
            validate_yaml_text("matches:\n  - trigger: ;x\n    replace: y\n", "test.yml").is_ok()
        );
    }

    #[test]
    fn whitespace_in_trigger_is_rejected() {
        let config = temp_config("whitespace");
        let path = config.join("match/base.yml");
        let result = upsert_snippet(&path, &input(&[";mein trigger"], "X"), None, &config);
        assert!(result.is_err());
    }

    #[test]
    fn shipped_example_file_is_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/base.yml");
        let records = list_records_in_file(&path).unwrap();
        assert!(records.len() >= 4);
        assert!(records.iter().any(|record| record.snippet.has_vars));
        assert!(records.iter().any(|record| record.snippet.kind == "Datum"));
        assert!(records
            .iter()
            .any(|record| record.snippet.kind == "Formular"));
    }

    #[test]
    fn prefix_triggers_are_limited_to_word_end() {
        // `#m` darf nicht schon auslösen, während der Nutzer `#mfg` tippt.
        // `right_word: true` verhindert das: der Kurztrigger expandiert
        // nur, wenn direkt danach ein Worttrennzeichen kommt.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/aktivaid-migrated.yml");
        let text = fs::read_to_string(&path).unwrap();

        for trigger in ["#m", "#dgt", "#lgt", "#pb"] {
            let needle = format!("trigger: \"{trigger}\"");
            let position = text
                .find(&needle)
                .unwrap_or_else(|| panic!("{trigger} fehlt"));
            let entry = &text[position..(position + 240).min(text.len())];
            assert!(
                entry.contains("right_word: true"),
                "{trigger} braucht right_word: true, sonst werden längere Trigger verdeckt"
            );
        }
    }

    #[test]
    fn migrated_aktivaid_file_is_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/aktivaid-migrated.yml");
        let records = list_records_in_file(&path).unwrap();
        assert_eq!(records.len(), 31, "alle Hotstrings müssen übernommen sein");

        let by_trigger = |trigger: &str| {
            records
                .iter()
                .find(|record| record.snippet.triggers.iter().any(|t| t == trigger))
                .unwrap_or_else(|| panic!("Trigger {trigger} fehlt"))
        };

        // Umlaute aus der Windows-1252-Quelle müssen korrekt dekodiert sein.
        assert!(by_trigger("#dgt").snippet.replace.contains("Gruß"));
        assert!(by_trigger("#lgt").snippet.replace.contains("Grüße"));
        assert!(by_trigger("#adr").snippet.replace.contains("Roßdorf"));
        assert!(by_trigger("#hb").snippet.replace.contains("schön"));

        // AHK-Escapes -> Kontrollzeichen
        assert!(by_trigger("#fm").snippet.replace.contains('\t'));
        assert!(by_trigger("#pb").snippet.replace.contains('\t'));
        assert!(by_trigger("#erl").snippet.replace.ends_with('\n'));
        assert_eq!(by_trigger("#mt").snippet.replace, "+49 1578 7060397");

        // Die beiden AHK-Datumsskripte sind jetzt Espanso-Variablen.
        assert_eq!(by_trigger("#heute").snippet.kind, "Datum");
        assert_eq!(by_trigger("#morgen").snippet.kind, "Datum");

        // Keine Doppeltriggers innerhalb der Datei.
        let mut triggers: Vec<&str> = Vec::new();
        for record in &records {
            triggers.extend(record.snippet.triggers.iter().map(String::as_str));
        }
        let unique: std::collections::HashSet<_> = triggers.iter().collect();
        assert_eq!(unique.len(), triggers.len());
    }
}
