//! Bibliothek von EspansoGUI.
//!
//! Die native Oberfläche (`src/bin/egui_app.rs`, egui/eframe) ist nur
//! Darstellung. Alles, was mit Dateien zu tun hat – YAML lesen und schreiben,
//! Backups, Validierung, Duplikatprüfung und Espanso-Steuerung – liegt in
//! `model` und ist mit Tests abgesichert (`cargo test --lib`).
//!
//! `i18n` enthält die Fluent-Übersetzungen der Oberfläche (Deutsch,
//! Englisch, Französisch, Italienisch).

/// Datenschicht: YAML-Logik, Backups, Espanso-Steuerung + Tests.
pub mod model;

/// Übersetzungen für die egui-Oberfläche (Fluent).
pub mod i18n;
