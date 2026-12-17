# EspansoGUI (natives Rust/egui)

Eine kleine Windows-App zur Verwaltung deiner Espanso-Textbausteine.
Die zuverlässige Tastatur-Engine ist **Espanso** – diese App bearbeitet nur
dessen YAML-Dateien. Kein Server, kein Konto, keine Cloud, keine Telemetrie.

Die Oberfläche ist komplett nativ in Rust/egui geschrieben: **kein WebView,
kein Node.js, kein Browser** – nur eine einzelne EXE.

## Warum diese Kombination

- **Espanso** erledigt das schwierige Stück: Low-Level-Tastatur-Hook,
  Auslösung nach Leertaste/Punkt/Tab/Enter, Umlaute, Dead Keys, Formulare,
  Datum, Regex, App-Profile.
- **Diese GUI** erledigt das Bequeme: Bausteine suchen, anlegen, ändern,
  löschen – ohne von Hand in YAML zu graben. Ein YAML-Expertenmodus bleibt
  für Everything-and-the-kitchen-sink erhalten.

## Voraussetzungen

- Windows 10/11
- Espanso, z. B.:

```powershell
winget install Espanso.Espanso
```

## Starten

Fertige EXE nach dem Bauen:

```text
src\target\release\EspansoGUI.exe
```

Einfach doppelklicken. Es wird nichts weiter installiert.

## Neu bauen / Entwicklung

```powershell
cd E:\Rust\EspansoGUI\src

cargo test --lib        # 13 Tests: YAML-Logik + Übersetzungen
cargo run               # Entwicklungsversion starten
cargo build --release   # fertige EXE unter target\release\
```

## Konfigurationsordner

Standardmäßig liest und schreibt die App unter
`%APPDATA%\espanso\match\*.yml` – genau dort, wo Espanso seine Bausteine
erwartet.

Den Ordner kannst du in der App über **Config-Pfad** ändern. Der Pfad wird
unter `%LOCALAPPDATA%\TextbausteineGUI\settings.json` gespeichert. Alternativ
geht es auch pro Start über die Umgebungsvariable:

```powershell
$env:TEXTBAUSTEINE_CONFIG_DIR = "D:\Daten\NextCloud\Dokumente\espanso"
.\target\release\EspansoGUI.exe
```

Der gewählte Ordner muss einen Unterordner `match` enthalten. Das ist der
einfache Weg, die Bausteine über Nextcloud zu synchronisieren (oder ein Git-
Repo daraus zu machen).

## Funktionen

- Bausteine auflisten, suchen, anlegen, bearbeiten, löschen
- Mehrere Trigger pro Baustein (`;sig`, `;signatur`)
- `word`, `regex` und `label` werden unterstützt
- **Doppelte Trigger** über alle Match-Dateien hinweg erkennen
- **Neue Match-Dateien** anlegen und löschen (mit Rückfrage und Backup)
- **YAML-Expertenmodus**: Rohdatei anzeigen und direkt speichern
- **Backups**: Vor jedem Schreiben landet die alte Datei unter
  `<config>\gui-backups\`
- **Validierung**: YAML wird vor dem Speichern geparst und geprüft; bei
  Fehlern wird nichts überschrieben
- Espanso direkt neu laden / starten (Registerkarte **Datei**)

## Wichtige Details zur Datensicherheit

- Beim Bearbeiten werden nur die bekannten Felder (`trigger`, `triggers`,
  `replace`, `label`, `word`, `regex`) angefasst. **Unbekannte Schlüssel
  und `vars` bleiben erhalten** – Formulare, Datum und Skripte funktionieren
  also nach dem Speichern weiter (mit Tests abgesichert).
- Mehrzeilige Texte werden als YAML-Block (`|-`) geschrieben; Umlaute und
  `ß` bleiben korrekt erhalten.
- **Einschränkung:** Kommentare in der YAML-Datei werden beim Speichern
  nicht beibehalten (weder über die normale Oberfläche noch über den
  YAML-Expertenmodus), weil `serde_yaml` keine Kommentare erhält. Die
  Backups enthalten jeweils die alte Version.

## Espanso-2.x-Besonderheiten (wichtig)

Espanso 2.4.1 installiert auf Windows `espansod.exe` (kein `espanso.exe` im
PATH). Die App findet beide über die Exe-Suche. Die Buttons nutzen die
2.x-Dienstbefehle (`service start` / `service restart`).

Auf diesem System lieferte der Standard-Inject-Backend verstümmelte Texte
(z. B. `aann@example.mmm` statt `max.mustermann@example.com`) – ein
Backspace-/Keystroke-Race. Deshalb steht in
`%APPDATA%\espanso\config\default.yml`:

```yml
backend: clipboard
preserve_clipboard: true
pre_paste_delay: 300
paste_shortcut_event_delay: 20
restore_clipboard_delay: 500
win32_exclude_orphan_events: true
```

Der Ordner muss **sowohl** `config\default.yml` als auch `match\base.yml`
enthalten – fehlt `config\`, bricht Espanso mit „missing config directory"
ab.

Formulare brauchen in Espanso 2.x einen `layout`-Parameter (alte 1.x-Syntax
mit `fields:` funktioniert nicht):

```yml
- trigger: ";hallo"
  replace: "Hallo {{form1.name}}, vielen Dank für deine Nachricht."
  vars:
    - name: form1
      type: form
      params:
        layout: "Name: [[name]]"
```

**Hinweis zu SendKeys/Tests:** Mit `win32_exclude_orphan_events: true`
ignoriert Espanso software-generierte Tastaturevents (z. B. PowerShell
`SendKeys`). Für automatisierte Tests muss die Option temporär auf `false`
gesetzt und danach wieder zurückgesetzt werden.

## Beispielbausteine und Migration

`examples/base.yml` enthält vier Bausteine zum Direktkopieren: Signatur mit
Umlauten, E-Mail, dynamisches Datum und ein Formularfeld.

Die alte `Hotstrings.ini` von ac'tivAid lag Windows-1252-kodiert vor. Alle
31 Hotstrings wurden nach `examples/aktivaid-migrated.yml` übersetzt und
liegen als `%APPDATA%\espanso\match\base.yml` aktiv vor. Die alten Demo-
Bausteine wurden vorher nach `%APPDATA%\espanso\gui-backups\` gesichert.

Wichtige Übersetzungsregeln:

- `{ENTER}` und `` `r `` → Zeilenumbruch; `{TAB}` → Tab
- `{#}`, `{!}`, `{+}`, `` `: `` → literale Zeichen `# ! + :`
- `#heute` → Espanso-`date`-Variable `%d.%m.%Y`; `#morgen` mit `offset: 86400`
- `:C:` (case-sensitive) bei `zb` / `Zb` → zwei getrennte Trigger
- **Präfix-Konflikte:** `#m`, `#dgt`, `#lgt`, `#pb`, `#mb` sind Präfixe
  längerer Trigger. Sie haben `right_word: true`, damit der Kurztrigger nur
  am Wortende auslöst und der längere gewinnt.

Zwei Tests in `src/model.rs` prüfen die 31 Einträge inklusive
Umlauts, Tabs, Newlines, Datum-Variablen und der Präfix-Absicherung.

## Sprachen

Die Oberfläche ist **viersprachig**: Deutsch, Englisch, Französisch,
Italienisch. `de-DE` ist die vollständige Fallback-Sprache.

- **Umschalten:** Dropdown in der Titelleiste (`DE`, `EN`, `FR`, `IT`).
- **Gespeichert** wird die Kennung als `language` in
  `%LOCALAPPDATA%\TextbausteineGUI\settings.json` – derselben Datei wie
  `theme` und `config_dir`. Beim ersten Start gilt die Systemsprache.
- **Dateien:** `src/i18n/{de-DE,en-US,fr-FR,it-IT}/main.ftl`,
  konfiguriert in `src/i18n.toml`. Das `fl!()`-Makro prüft
  Nachrichten-IDs und Argumente schon beim Kompilieren; die Dateien
  werden über `rust-embed` ins Binary eingebettet.
- Eine weitere Sprache: neues Verzeichnis mit `main.ftl` anlegen und in
  `src/i18n.rs` bei `LANGUAGES` eintragen. Ein Test prüft, dass
  alle Sprachen dieselben Nachrichten-IDs wie der Fallback haben.

## Projektstruktur

```text
E:\Rust\EspansoGUI\
├── src\
│   ├── Cargo.toml / Cargo.lock
│   ├── i18n.toml              Fallback-Sprache, Fluent-Konfiguration
│   ├── assets\icon.png        eingebettetes App-Icon
│   ├── i18n\
│   │   ├── de-DE\main.ftl     Deutsch (Fallback)
│   │   ├── en-US\main.ftl     Englisch
│   │   ├── fr-FR\main.ftl     Französisch
│   │   └── it-IT\main.ftl     Italienisch
│   ├── lib.rs                 nur Modul-Verweise
│   ├── i18n.rs                Fluent-Loader, Sprachwechsel, fl!()-Makro
│   ├── model.rs               YAML-Logik, Backups, Espanso + Tests
│   └── bin\egui_app.rs        egui-Oberfläche
├── examples\
│   ├── base.yml
│   └── aktivaid-migrated.yml
├── .gitignore
└── README.md
```

**Ein Satz zum Merken:** Die Oberfläche ist nur Darstellung – das Einlesen
der YAML-Dateien, die Validierung, die Backups und die Espanso-Steuerung
passieren in `src/model.rs` und sind durch Tests abgesichert.
