//! Alternative, native Oberfläche für EspansoGUI mit **egui/eframe**.
//!
//! Dieses Binary benutzt exakt dieselbe Datenschicht (`model.rs`) wie die
//! Tauri-App. Es gibt also nur *eine* Wahrheit für YAML, Backups,
//! Validierung und Espanso-Steuerung – ausgetauscht wird ausschließlich
//! die Darstellung.
//!
//! Starten:
//!     cargo run --bin EspansoGUI
//! Release:
//!     cargo build --release --bin EspansoGUI
//!
//! Dark Mode wird über `%LOCALAPPDATA%\TextbausteineGUI\settings.json`
//! geteilt (derselbe Key wie bei der Tauri-Variante). Fensterposition und
//! -größe übernimmt eframe selbst (`persist_window: true`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use eframe::egui::{self, Color32, Rounding, Shadow, Stroke};
use espanso_gui_lib::model::{self, DuplicateDto, SnippetInput, SnippetRecordDto};
use espanso_gui_lib::{fl, i18n};

/// App-Icon, eingebettet aus `src/assets/icon.png`.
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// Der gerade im Editor bearbeitete Baustein (Rohfelder der GUI).
#[derive(Default, Clone)]
struct Draft {
    /// Ein Trigger pro Zeile, so wie im Textfeld sichtbar.
    triggers: String,
    replace: String,
    label: String,
    word: bool,
    regex: bool,
}

/// Welcher Dialog gerade offen ist. `String`-Felder enthalten den
/// aktuellen Eingabewert, damit er beim Schließen erhalten bleibt.
enum Modal {
    NewFile(String),
    ConfigDir(String),
    ConfirmDelete {
        file: PathBuf,
        index: usize,
        name: String,
    },
    /// Bestätigung für das Löschen einer ganzen Match-Datei.
    ConfirmDeleteFile {
        path: PathBuf,
    },
    Duplicates(Vec<DuplicateDto>),
    Info(String),
}

/// Sammlung aller Button-Klicks eines Frames.
///
/// egui rendert in Closures; durch diese kleine Indirektion können wir
/// alle Änderungen am App-Zustand *nach* dem Rendern ausführen und
/// vermeiden Borrow-Konflikte im closures.
#[derive(Clone, Copy)]
enum Action {
    New,
    Save,
    Delete,
    Refresh,
    Duplicates,
    NewFile,
    OpenMatchFolder,
    OpenBackups,
    ConfigDir,
    EspansoStart,
    EspansoRestart,
    DeleteFile,
    Theme,
    ReloadYaml,
    SaveYaml,
}

/// Die zwei Arbeitsansichten im Lesebereich.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    /// Baustein-Editor.
    List,
    /// Roh-YAML der gewählten Datei.
    Expert,
}

/// Registerkarten des Menübands (MailCraft/Outlook-Prinzip).
#[derive(Clone, Copy, PartialEq, Eq)]
enum RibbonTab {
    Start,
    Einfuegen,
    Ansicht,
    Datei,
}

struct EguiApp {
    config_dir: PathBuf,
    espanso_path: Option<PathBuf>,
    files: Vec<PathBuf>,
    file_selection: Option<PathBuf>,

    records: Vec<SnippetRecordDto>,
    duplicates: Vec<DuplicateDto>,
    errors: Vec<String>,

    search: String,
    selected: Option<(PathBuf, usize)>,
    draft: Draft,

    status: String,
    dark: bool,
    /// Aktive Sprache (Kennung wie `de-DE`).
    language: String,

    view: View,
    ribbon_tab: RibbonTab,
    /// Geladenes App-Icon für die Kopfzeile (einmal pro Sitzung).
    icon_texture: Option<egui::TextureHandle>,
    expert_yaml: String,

    modal: Option<Modal>,
}

impl EguiApp {
    fn new() -> Self {
        let config_dir = model::resolve_config_dir();
        let espanso_path = model::find_espanso();

        // Theme und Sprache aus den gemeinsamen Einstellungen lesen.
        // Fällt nichts gespeichert vor, gelten dunkles Design und die
        // Systemsprache.
        let settings = model::load_settings();
        let dark = settings
            .get("theme")
            .map(|value| value != "light")
            .unwrap_or(true);
        let language = settings
            .get("language")
            .cloned()
            .unwrap_or_else(i18n::detect_system_language);

        let mut app = Self {
            config_dir,
            espanso_path,
            files: Vec::new(),
            file_selection: None,
            records: Vec::new(),
            duplicates: Vec::new(),
            errors: Vec::new(),
            search: String::new(),
            selected: None,
            draft: Draft::default(),
            status: fl!("status-ready").to_string(),
            dark,
            language,
            view: View::List,
            ribbon_tab: RibbonTab::Start,
            icon_texture: None,
            expert_yaml: String::new(),
            modal: None,
        };
        app.refresh();
        app
    }

    /// Lädt alle Bausteine neu (gleiche Commands wie die Tauri-GUI).
    fn refresh(&mut self) {
        self.config_dir = model::resolve_config_dir();
        self.espanso_path = model::find_espanso();
        self.files = model::list_match_files(&self.config_dir);

        if self
            .file_selection
            .as_ref()
            .is_none_or(|p| !self.files.contains(p))
        {
            self.file_selection = self.files.first().cloned();
        }

        let (records, errors) = model::list_all_records(&self.config_dir);
        self.records = records;
        self.errors = errors;
        self.duplicates = model::find_duplicates(&self.config_dir);

        if self.selected.is_none() && !self.records.is_empty() {
            // Erst klonen, dann den eigenen Zustand ändern – sonst würde
            // eine unveränderliche Ausleihe von `records` zu lange leben.
            let first = self.records[0].clone();
            self.selected = Some((PathBuf::from(&first.file), first.index));
            self.populate_draft(&first);
        }

        if !self.errors.is_empty() {
            self.status = fl!("status-errors", errors = self.errors.join(" · "));
        } else if !self.duplicates.is_empty() {
            self.status = fl!("status-duplicates", count = self.duplicates.len().to_string());
        } else {
            self.status = fl!("status-loaded", count = self.records.len().to_string());
        }
    }

    /// Füllt den Editor aus einem Datensatz.
    fn populate_draft(&mut self, record: &SnippetRecordDto) {
        self.draft = Draft {
            triggers: record.snippet.triggers.join("\n"),
            replace: record.snippet.replace.clone(),
            label: record.snippet.label.clone(),
            word: record.snippet.word,
            regex: record.snippet.regex,
        };
        self.load_yaml();
    }

    /// Selection per Index in `self.records` setzen.
    fn select(&mut self, index: usize) {
        if let Some(record) = self.records.get(index).cloned() {
            self.selected = Some((PathBuf::from(&record.file), record.index));
            self.populate_draft(&record);
            self.status = fl!(
                "status-editing",
                trigger = record.snippet.trigger.clone(),
                file = record.file_name.clone()
            );
        }
    }

    fn clear_draft(&mut self) {
        self.selected = None;
        self.draft = Draft::default();
        self.status = fl!("status-new-snippet").to_string();
    }

    /// Roh-YAML der ausgewählten Datei laden.
    fn load_yaml(&mut self) {
        let file = self
            .selected
            .as_ref()
            .map(|(path, _)| path.clone())
            .or_else(|| self.file_selection.clone());
        if let Some(path) = file {
            match model::read_yaml_text(&path) {
                Ok(text) => self.expert_yaml = text,
                Err(error) => self.status = error,
            }
        }
    }

    /// Speichern – spiegelt `saveSnippet()` der Web-GUI.
    fn save(&mut self) {
        let triggers: Vec<String> = self
            .draft
            .triggers
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();

        if triggers.is_empty() {
            self.status = fl!("err-no-trigger").to_string();
            return;
        }
        if !self.draft.regex && triggers.iter().any(|t| t.chars().any(char::is_whitespace)) {
            self.status = fl!("err-trigger-space").to_string();
            return;
        }

        let (file, index) = match &self.selected {
            Some((path, index)) => (path.clone(), Some(*index)),
            None => (
                self.file_selection
                    .clone()
                    .unwrap_or_else(|| model::match_dir(&self.config_dir).join("base.yml")),
                None,
            ),
        };

        // Kollisionen mit anderen Bausteinen prüfen.
        let collisions: Vec<String> = self
            .records
            .iter()
            .filter(|record| match &self.selected {
                Some((path, index)) => {
                    *path != PathBuf::from(&record.file) || *index != record.index
                }
                None => true,
            })
            .flat_map(|record| {
                record
                    .snippet
                    .triggers
                    .iter()
                    .filter(|trigger| triggers.contains(trigger))
                    .map(|trigger| fl!("collision", trigger = trigger.clone(), file = record.file_name.clone()))
            })
            .collect();
        if !collisions.is_empty() {
            self.status = fl!("status-collisions", list = collisions.join(", "));
            self.modal = Some(Modal::Info(fl!(
                "info-collisions",
                list = collisions.join("\n")
            )));
            return;
        }

        let input = SnippetInput {
            triggers,
            replace: self.draft.replace.clone(),
            label: self.draft.label.clone(),
            word: self.draft.word,
            regex: self.draft.regex,
        };

        match model::upsert_snippet(&file, &input, index, &self.config_dir) {
            Ok(saved_index) => {
                self.selected = Some((file, saved_index));
                self.refresh();
                let found = self
                    .records
                    .iter()
                    .find(|record| {
                        self.selected.as_ref().is_some_and(|(path, index)| {
                            *path == PathBuf::from(&record.file) && *index == record.index
                        })
                    })
                    .cloned();
                if let Some(record) = found {
                    self.populate_draft(&record);
                }
                self.status = fl!("status-saved").to_string();
            }
            Err(error) => self.status = error,
        }
    }

    /// Löscht den ausgewählten Baustein (nach Rückfrage).
    fn delete(&mut self, file: PathBuf, index: usize) {
        match model::delete_snippet(&file, index, &self.config_dir) {
            Ok(()) => {
                self.clear_draft();
                self.refresh();
                self.status = fl!("status-deleted").to_string();
            }
            Err(error) => self.status = error,
        }
    }

    /// Theme umschalten und dauerhaft speichern.
    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.dark = !self.dark;
        let mut settings = model::load_settings();
        settings.insert(
            "theme".to_string(),
            if self.dark { "dark" } else { "light" }.to_string(),
        );
        if let Err(error) = model::save_settings(&settings) {
            self.status = error;
        }
        apply_visuals(ctx, self.dark);
    }

    /// Sprache umstellen und dauerhaft in `settings.json` speichern.
    fn switch_language(&mut self, language: &str) {
        if language == self.language {
            return;
        }
        if let Err(error) = i18n::set_language(language) {
            self.status = error;
            return;
        }
        self.language = language.to_string();
        let mut settings = model::load_settings();
        settings.insert("language".to_string(), language.to_string());
        if let Err(error) = model::save_settings(&settings) {
            self.status = error;
            return;
        }
        self.status = fl!("status-ready");
    }

    /// Führt einen Button-Klick aus.
    fn handle(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::New => self.clear_draft(),
            Action::Save => self.save(),
            Action::Delete => {
                if let Some((file, index)) = self.selected.clone() {
                    self.modal = Some(Modal::ConfirmDelete {
                        file,
                        index,
                        name: self
                            .draft
                            .triggers
                            .lines()
                            .next()
                            .unwrap_or("Baustein")
                            .to_string(),
                    });
                }
            }
            Action::Refresh => self.refresh(),
            Action::Duplicates => self.modal = Some(Modal::Duplicates(self.duplicates.clone())),
            Action::NewFile => self.modal = Some(Modal::NewFile("arbeit".to_string())),
            Action::OpenMatchFolder => {
                if let Err(error) = model::open_folder(&model::match_dir(&self.config_dir)) {
                    self.status = error;
                }
            }
            Action::OpenBackups => {
                if let Err(error) = model::open_folder(&model::backup_dir(&self.config_dir)) {
                    self.status = error;
                }
            }
            Action::ConfigDir => {
                self.modal = Some(Modal::ConfigDir(
                    self.config_dir.to_string_lossy().to_string(),
                ));
            }
            Action::EspansoStart => {
                self.status = match model::run_espanso(&["service", "start"]) {
                    Ok(output) => output,
                    Err(error) => error,
                };
            }
            Action::EspansoRestart => {
                self.status = match model::run_espanso(&["service", "restart"]) {
                    Ok(output) => output,
                    Err(error) => error,
                };
            }
            Action::DeleteFile => {
                if let Some(path) = self.file_selection.clone() {
                    self.modal = Some(Modal::ConfirmDeleteFile { path });
                } else {
                    self.status = fl!("err-no-file-selected").to_string();
                }
            }
            Action::Theme => self.toggle_theme(ctx),
            Action::ReloadYaml => self.load_yaml(),
            Action::SaveYaml => {
                let file = self
                    .selected
                    .as_ref()
                    .map(|(path, _)| path.clone())
                    .or_else(|| self.file_selection.clone());
                if let Some(path) = file {
                    match model::save_yaml_text(&path, &self.expert_yaml, &self.config_dir) {
                        Ok(()) => {
                            self.refresh();
                            self.status = fl!("status-yaml-saved").to_string();
                        }
                        Err(error) => self.status = fl!("status-yaml-error", error = error),
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ArtCraft-inspiriertes Design
// ---------------------------------------------------------------------------
//
// Merkmale der Craft-Apps: dunkle Werkstatt-Optik, 1px-Hairlines statt
// Schatten, eckige Kanten, Mono-Beschriftungen, nummerierte Bereiche und
// ein feines Raster im Hintergrund. Alles wird über Visuals und ein paar
// kleine Helfer erreicht – ohne eigene Widgets zu schreiben.

// ---------------------------------------------------------------------------
// MailCraft-inspiriertes Design
// ---------------------------------------------------------------------------
//
// Kein Workshop-Raster: ein neutrales, graues Desktop-Design mit Menüband
// (Registerkarten + Gruppen), Ordnerleiste, Nachrichtenliste und Lesebereich.
// Genau dieses Muster nutzt MailCraft (und das klassische Outlook).

/// Zurückhaltendes Outlook-Blau als Akzent.
fn accent() -> Color32 {
    Color32::from_rgb(68, 114, 196)
}

/// Neutrales Grau-Thema, hell oder dunkel.
fn mailcraft_visuals(dark: bool) -> egui::Visuals {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    let hairline = if dark {
        Color32::from_rgb(70, 70, 70)
    } else {
        Color32::from_rgb(210, 210, 210)
    };
    let base = if dark {
        Color32::from_rgb(43, 43, 43)
    } else {
        Color32::from_rgb(245, 245, 245)
    };
    let panel = if dark {
        Color32::from_rgb(48, 48, 48)
    } else {
        Color32::from_rgb(240, 240, 240)
    };

    visuals.dark_mode = dark;
    visuals.window_fill = base;
    visuals.panel_fill = panel;
    visuals.window_rounding = Rounding::same(3.0);
    visuals.menu_rounding = Rounding::same(2.0);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.window_stroke = Stroke::new(1.0_f32, hairline);
    visuals.faint_bg_color = if dark {
        Color32::from_rgb(55, 55, 55)
    } else {
        Color32::from_rgb(232, 232, 232)
    };
    visuals.extreme_bg_color = if dark {
        Color32::from_rgb(32, 32, 32)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    visuals.code_bg_color = visuals.extreme_bg_color;
    visuals.hyperlink_color = accent();
    visuals.striped = false;
    visuals.selection.bg_fill = if dark {
        Color32::from_rgb(38, 79, 120)
    } else {
        Color32::from_rgb(207, 226, 255)
    };

    let widgets = [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ];
    for widget in widgets {
        widget.rounding = Rounding::same(2.0);
        widget.bg_stroke = Stroke::new(1.0_f32, hairline);
    }
    visuals.widgets.inactive.weak_bg_fill = if dark {
        Color32::from_rgb(60, 60, 60)
    } else {
        Color32::from_rgb(250, 250, 250)
    };
    visuals.widgets.hovered.weak_bg_fill = if dark {
        Color32::from_rgb(72, 72, 72)
    } else {
        Color32::from_rgb(230, 236, 248)
    };
    visuals.widgets.active.weak_bg_fill = if dark {
        Color32::from_rgb(38, 79, 120)
    } else {
        Color32::from_rgb(207, 226, 255)
    };

    visuals
}

/// Theme im Kontext setzen (jeden Frame, idempotent).
fn apply_visuals(ctx: &egui::Context, dark: bool) {
    ctx.set_visuals(mailcraft_visuals(dark));
}

/// Kleine Beschriftung in normaler UI-Schrift, wie im Menüband.
fn small_label(ui: &mut egui::Ui, text: impl Into<String>, color: Color32) {
    ui.label(egui::RichText::new(text).size(11.5).color(color));
}

/// Karte mit abgerundeten Ecken und 1px-Rand – wie die Bereiche in MailCraft.
fn card_frame(dark: bool) -> egui::Frame {
    let border = if dark {
        Color32::from_rgb(68, 68, 68)
    } else {
        Color32::from_rgb(210, 210, 210)
    };
    let fill = if dark {
        Color32::from_rgb(51, 51, 51)
    } else {
        Color32::from_rgb(250, 250, 250)
    };
    egui::Frame {
        inner_margin: egui::Margin::same(10.0),
        rounding: Rounding::same(6.0),
        stroke: Stroke::new(1.0_f32, border),
        fill,
        shadow: Shadow::NONE,
        ..Default::default()
    }
}

/// Eine Schaltfläche im Menüband; der Klick wird gesammelt.
fn ribbon_button(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    button_action: Action,
    out: &mut Option<Action>,
) {
    if ui
        .button(egui::RichText::new(label.into()).size(11.5))
        .clicked()
    {
        *out = Some(button_action);
    }
}

impl eframe::App for EguiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_visuals(ctx, self.dark);

        // Icon einmalig als Texture in den GPU-Speicher laden.
        if self.icon_texture.is_none() {
            if let Ok(loaded) = image::load_from_memory(APP_ICON_PNG) {
                let rgba = loaded.to_rgba8();
                let (width, height) = rgba.dimensions();
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    rgba.as_raw(),
                );
                self.icon_texture = Some(ctx.load_texture(
                    "espansogui-icon",
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }

        let dark = self.dark;
        let strong = if dark {
            Color32::from_gray(225)
        } else {
            Color32::from_gray(35)
        };
        let muted = if dark {
            Color32::from_gray(150)
        } else {
            Color32::from_gray(100)
        };

        // Gesammelte Klicks erst nach dem Rendern anwenden.
        let mut action: Option<Action> = None;
        let mut needs_yaml_reload = false;
        let mut selected_click: Option<usize> = None;
        let mut folder_click: Option<PathBuf> = None;
        let mut next_view: Option<View> = None;
        let mut next_tab: Option<RibbonTab> = None;
        let mut picked_language: Option<&'static str> = None;

        // -------------------------------------------------------- Titelleiste
        egui::TopBottomPanel::top("titlebar")
            .exact_height(30.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Das eingebettete App-Icon.
                    if let Some(texture) = &self.icon_texture {
                        ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(18.0, 18.0)));
                        ui.add_space(4.0);
                    }
                    small_label(ui, "EspansoGUI", strong);
                    small_label(ui, fl!("subtitle"), muted);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(if dark { "☀" } else { "☾" }).clicked() {
                            action = Some(Action::Theme);
                        }
                        // Kleines Sprach-Dropdown mit allen vier Sprachen.
                        let current_language = self.language.clone();
                        egui::ComboBox::from_id_salt("titlebar-language")
                            .selected_text(i18n::language_code(&current_language))
                            .width(52.0)
                            .show_ui(ui, |ui| {
                                for (id, _) in i18n::LANGUAGES {
                                    let label = format!(
                                        "{} · {}",
                                        i18n::language_code(id),
                                        i18n::language_name(id)
                                    );
                                    if ui
                                        .selectable_label(current_language == *id, label)
                                        .on_hover_text(fl!("language-tooltip"))
                                        .clicked()
                                    {
                                        picked_language = Some(*id);
                                    }
                                }
                            });
                    });
                });
            });

        // -------------------------------------------------- Menüband: Register
        egui::TopBottomPanel::top("ribbon_tabs")
            .exact_height(26.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let tabs: [(String, RibbonTab); 4] = [
                        (fl!("tab-file"), RibbonTab::Datei),
                        (fl!("tab-start"), RibbonTab::Start),
                        (fl!("tab-insert"), RibbonTab::Einfuegen),
                        (fl!("tab-view"), RibbonTab::Ansicht),
                    ];
                    for (label, tab) in tabs {
                        if ui.selectable_label(self.ribbon_tab == tab, label).clicked() {
                            next_tab = Some(tab);
                        }
                    }
                });
            });

        // --------------------------------------------- Menüband: Befehlsgruppen
        egui::TopBottomPanel::top("ribbon")
            .exact_height(46.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| match self.ribbon_tab {
                    RibbonTab::Start => {
                        ribbon_button(ui, fl!("action-new"), Action::New, &mut action);
                        ribbon_button(ui, fl!("action-save"), Action::Save, &mut action);
                        ribbon_button(ui, fl!("action-delete"), Action::Delete, &mut action);
                        ui.separator();
                        ribbon_button(ui, fl!("action-refresh"), Action::Refresh, &mut action);
                        ribbon_button(ui, fl!("action-duplicates"), Action::Duplicates, &mut action);
                    }
                    RibbonTab::Einfuegen => {
                        ribbon_button(ui, fl!("action-new-file"), Action::NewFile, &mut action);
                        ui.separator();
                        ribbon_button(ui, fl!("action-match-folder"), Action::OpenMatchFolder, &mut action);
                        ribbon_button(ui, fl!("action-backups"), Action::OpenBackups, &mut action);
                        ribbon_button(ui, fl!("action-config-dir"), Action::ConfigDir, &mut action);
                    }
                    RibbonTab::Ansicht => {
                        if ui
                            .selectable_label(self.view == View::List, fl!("view-snippet"))
                            .clicked()
                        {
                            next_view = Some(View::List);
                        }
                        if ui
                            .selectable_label(self.view == View::Expert, fl!("view-expert"))
                            .clicked()
                        {
                            next_view = Some(View::Expert);
                        }
                        ui.separator();
                        small_label(ui, fl!("label-espanso-config"), muted);
                        small_label(ui, self.config_dir.to_string_lossy(), muted);
                    }
                    RibbonTab::Datei => {
                        ribbon_button(ui, fl!("action-espanso-start"), Action::EspansoStart, &mut action);
                        ribbon_button(ui, fl!("action-espanso-restart"), Action::EspansoRestart, &mut action);
                        ui.separator();
                        ribbon_button(ui, fl!("action-delete-file"), Action::DeleteFile, &mut action);
                        ui.separator();
                        small_label(ui, fl!("settings-language"), muted);
                        let current_language = self.language.clone();
                        egui::ComboBox::from_id_salt("filetab-language")
                            .selected_text(i18n::language_code(&current_language))
                            .width(52.0)
                            .show_ui(ui, |ui| {
                                for (id, _) in i18n::LANGUAGES {
                                    let label = format!(
                                        "{} – {}",
                                        i18n::language_code(id),
                                        i18n::language_name(id)
                                    );
                                    if ui
                                        .selectable_label(current_language == *id, label)
                                        .on_hover_text(fl!("language-tooltip"))
                                        .clicked()
                                    {
                                        picked_language = Some(*id);
                                    }
                                }
                            });
                    }
                });
            });

        if let Some(id) = picked_language {
            self.switch_language(id);
        }

        // ------------------------------------------------------- Ordnerleiste
        egui::SidePanel::left("folders")
            .exact_width(190.0)
            .resizable(false)
            .show(ctx, |ui| {
                // Etwas Abstand zum Menüband, wie in MailCraft.
                ui.add_space(6.0);
                card_frame(dark).show(ui, |ui| {
                    small_label(ui, fl!("section-files"), muted);
                    ui.separator();
                    for file in &self.files {
                        let name = file
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        if ui
                            .selectable_label(self.file_selection.as_ref() == Some(file), name)
                            .clicked()
                        {
                            folder_click = Some(file.clone());
                        }
                    }
                    if self.files.is_empty() {
                        small_label(ui, fl!("no-file"), muted);
                    }
                });

                ui.add_space(6.0);

                card_frame(dark).show(ui, |ui| {
                    small_label(
                        ui,
                        fl!(
                            "espanso-path",
                            path = self
                                .espanso_path
                                .as_ref()
                                .map(|path| path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string())
                                .unwrap_or_else(|| fl!("not-found"))
                        ),
                        muted,
                    );
                });
            });

        // ---------------------------------------------------------- Statusbar
        egui::TopBottomPanel::bottom("status")
            .exact_height(26.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&self.status);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        small_label(ui, fl!("status-footer"), muted);
                    });
                });
            });

        // ------------------------------------- Arbeitsbereich: Liste + Lesen
        let view = self.view;
        egui::CentralPanel::default().show(ctx, |ui| {
            let query = self.search.trim().to_lowercase();
            let visible: Vec<usize> = (0..self.records.len())
                .filter(|&index| {
                    if query.is_empty() {
                        return true;
                    }
                    let record = &self.records[index];
                    [
                        record.snippet.trigger.as_str(),
                        record.snippet.label.as_str(),
                        record.snippet.replace.as_str(),
                        record.file_name.as_str(),
                    ]
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query))
                })
                .collect();

            ui.columns(2, |columns| {
                // ---- Nachrichtenliste entspricht: Bausteinliste ----
                columns[0].vertical(|ui| {
                    card_frame(dark).show(ui, |ui| {
                        small_label(ui, fl!("section-snippets"), muted);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .hint_text(fl!("search-hint"))
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        ui.separator();

                        egui::ScrollArea::vertical().show(ui, |ui| {
                            egui::Grid::new("snippets").num_columns(4).show(ui, |ui| {
                                for heading in [fl!("col-trigger"), fl!("col-preview"), fl!("col-type"), fl!("col-file")] {
                                    ui.strong(heading);
                                }
                                ui.end_row();

                                for &index in &visible {
                                    let record = &self.records[index];
                                    let is_selected =
                                        self.selected.as_ref().is_some_and(|(path, pos)| {
                                            *path == PathBuf::from(&record.file)
                                                && *pos == record.index
                                        });

                                    if ui
                                        .selectable_label(
                                            is_selected,
                                            egui::RichText::new(&record.snippet.trigger)
                                                .monospace(),
                                        )
                                        .clicked()
                                    {
                                        selected_click = Some(index);
                                    }
                                    ui.label(&record.snippet.preview);
                                    ui.label(&record.snippet.kind);
                                    small_label(ui, record.file_name.clone(), muted);
                                    ui.end_row();
                                }
                            });
                        });
                        ui.label(fl!(
                            "list-count",
                            shown = visible.len().to_string(),
                            total = self.records.len().to_string()
                        ));
                    });
                });

                // ---- Lesebereich entspricht: Editor ----
                columns[1].vertical(|ui| {
                    card_frame(dark).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(view == View::List, fl!("view-snippet"))
                                .clicked()
                            {
                                next_view = Some(View::List);
                            }
                            if ui
                                .selectable_label(view == View::Expert, fl!("view-expert"))
                                .clicked()
                            {
                                next_view = Some(View::Expert);
                            }
                        });
                        ui.separator();

                        if view == View::Expert {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.expert_yaml)
                                    .desired_rows(24)
                                    .font(egui::TextStyle::Monospace),
                            );
                            ui.horizontal(|ui| {
                                ribbon_button(
                                    ui,
                                    fl!("action-reload-yaml"),
                                    Action::ReloadYaml,
                                    &mut action,
                                );
                                ribbon_button(ui, fl!("action-save-yaml"), Action::SaveYaml, &mut action);
                            });
                        } else {
                            // Labels stehen über den Feldern, damit Trigger,
                            // Bezeichnung und Ersetzung die volle Breite nutzen.
                            small_label(ui, fl!("label-trigger"), muted);
                            ui.add(
                                egui::TextEdit::multiline(&mut self.draft.triggers)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY)
                                    .font(egui::TextStyle::Monospace),
                            );
                            ui.add_space(6.0);

                            small_label(ui, fl!("label-label"), muted);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.draft.label)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(6.0);

                            small_label(ui, fl!("label-options"), muted);
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut self.draft.word, "word");
                                ui.checkbox(&mut self.draft.regex, "regex");
                            });
                            ui.add_space(6.0);

                            small_label(ui, fl!("label-replace"), muted);
                            ui.add(
                                egui::TextEdit::multiline(&mut self.draft.replace)
                                    .desired_rows(12)
                                    .desired_width(f32::INFINITY),
                            );
                        }
                    });
                });
            });
        });

        // -------------------------------------------------- gesammelte Aktionen
        if let Some(tab) = next_tab {
            self.ribbon_tab = tab;
        }
        if let Some(target) = next_view {
            self.view = target;
            if target == View::Expert {
                self.load_yaml();
            }
        }
        if let Some(path) = folder_click {
            self.file_selection = Some(path);
            needs_yaml_reload = true;
        }
        if needs_yaml_reload {
            self.load_yaml();
        }
        if let Some(index) = selected_click {
            self.select(index);
        }
        if let Some(button_action) = action {
            self.handle(button_action, ctx);
        }

        self.render_modal(ctx);
    }
}

impl EguiApp {
    /// Zeigt den aktuellen Dialog (Bestätigung, Eingabe oder Hinweis).
    fn render_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut modal_taken = self.modal.take();

        if let Some(modal) = modal_taken.as_mut() {
            let title = match modal {
                Modal::NewFile(_) => fl!("modal-new-file"),
                Modal::ConfigDir(_) => fl!("modal-config-dir"),
                Modal::ConfirmDelete { .. } => fl!("modal-delete-snippet"),
                Modal::ConfirmDeleteFile { .. } => fl!("action-delete-file"),
                Modal::Duplicates(_) => fl!("modal-duplicates"),
                Modal::Info(_) => fl!("modal-info"),
            };

            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| match modal {
                    Modal::NewFile(name) => {
                        ui.label(fl!("label-file-name"));
                        ui.text_edit_singleline(name);
                        if ui.button(fl!("action-create")).clicked() {
                            match model::create_match_file(
                                &model::match_dir(&self.config_dir).join(format!("{name}.yml")),
                                &self.config_dir,
                            ) {
                                Ok(()) => {
                                    self.refresh();
                                    self.status = fl!("status-file-created").to_string();
                                    close = true;
                                }
                                Err(error) => self.status = error,
                            }
                        }
                    }
                    Modal::ConfigDir(path) => {
                        ui.label(fl!("label-config-path"));
                        ui.text_edit_singleline(path);
                        if ui.button(fl!("action-apply")).clicked() {
                            match model::save_config_dir(&PathBuf::from(path.as_str())) {
                                Ok(()) => {
                                    self.refresh();
                                    self.status = fl!("status-config-applied").to_string();
                                    close = true;
                                }
                                Err(error) => self.status = error,
                            }
                        }
                    }
                    Modal::ConfirmDelete { file, index, name } => {
                        ui.label(fl!("confirm-delete-snippet", name = name.clone()));
                        ui.label(fl!("confirm-backup"));
                        ui.horizontal(|ui| {
                            if ui.button(fl!("action-delete")).clicked() {
                                self.delete(file.clone(), *index);
                                close = true;
                            }
                            if ui.button(fl!("action-cancel")).clicked() {
                                close = true;
                            }
                        });
                    }
                    Modal::ConfirmDeleteFile { path } => {
                        ui.label(fl!(
                            "confirm-delete-file",
                            name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string()
                        ));
                        ui.label(fl!("confirm-file-inactive"));
                        ui.label(fl!("confirm-file-backup"));
                        ui.horizontal(|ui| {
                            if ui.button(fl!("action-delete-file")).clicked() {
                                match model::delete_match_file(path, &self.config_dir) {
                                    Ok(()) => {
                                        self.file_selection = None;
                                        self.selected = None;
                                        self.draft = Draft::default();
                                        self.refresh();
                                        self.status =
                                            fl!("status-file-deleted").to_string();
                                        close = true;
                                    }
                                    Err(error) => self.status = error,
                                }
                            }
                            if ui.button(fl!("action-cancel")).clicked() {
                                close = true;
                            }
                        });
                    }
                    Modal::Duplicates(duplicates) => {
                        if duplicates.is_empty() {
                            ui.label(fl!("no-duplicates"));
                        } else {
                            for duplicate in duplicates {
                                ui.label(fl!(
                                    "duplicate-entry",
                                    trigger = duplicate.trigger.clone(),
                                    places = duplicate.places.join(", ")
                                ));
                            }
                        }
                        if ui.button(fl!("action-close")).clicked() {
                            close = true;
                        }
                    }
                    Modal::Info(message) => {
                        ui.label(message.as_str());
                        if ui.button(fl!("action-close")).clicked() {
                            close = true;
                        }
                    }
                });

            // Beim Löschen wurde der Modal-State durch self.delete()
            // verändert; trotzdem schließen.
            if close {
                self.modal = None;
            } else {
                self.modal = modal_taken;
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    // Sprache festlegen: gespeicherte Wahl oder – beim ersten Start – die
    // Systemsprache (Deutsch/Englisch/Französisch/Italienisch).
    let mut settings = model::load_settings();
    let language = settings
        .get("language")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .unwrap_or_else(i18n::detect_system_language);
    if let Err(error) = i18n::set_language(&language) {
        eprintln!("Sprache {language} konnte nicht geladen werden: {error}");
    }
    settings.insert("language".to_string(), language);
    let _ = model::save_settings(&settings);

    // Eingebettetes PNG als Fenstericon.
    let window_icon = image::load_from_memory(APP_ICON_PNG).ok().map(|loaded| {
        let rgba = loaded.to_rgba8();
        let (width, height) = rgba.dimensions();
        egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        }
    });

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("EspansoGUI")
        .with_inner_size([1240.0, 820.0])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = window_icon {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        // eframe kümmert sich selbst um Position und Größe.
        persist_window: true,
        centered: false,
        ..Default::default()
    };

    eframe::run_native(
        "EspansoGUI",
        options,
        Box::new(|cc| {
            let dark = model::load_settings()
                .get("theme")
                .map(|value| value != "light")
                .unwrap_or(true);
            apply_visuals(&cc.egui_ctx, dark);
            Ok(Box::new(EguiApp::new()))
        }),
    )
}
