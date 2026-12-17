## EspansoGUI (egui) – Deutsch (Fallback, vollständig)

subtitle = lokale Textbausteine
language-tooltip = Sprache auswählen

## Registerkarten
tab-file = Datei
tab-start = Start
tab-insert = Einfügen
tab-view = Ansicht

## Menüband
action-new = + Neu
action-save = Speichern
action-delete = Löschen
action-refresh = Aktualisieren
action-duplicates = Duplikate prüfen
action-new-file = Neue Datei
action-match-folder = Match-Ordner
action-backups = Backups
action-config-dir = Config-Pfad
view-snippet = Baustein bearbeiten
view-expert = YAML (Experte)
label-espanso-config = Espanso-Konfiguration
action-espanso-start = Espanso starten
action-espanso-restart = Espanso neu laden
action-delete-file = Datei löschen

## Ordnerleiste und Status
section-files = DATEIEN
no-file = Keine Datei – bitte anlegen
espanso-path = Espanso: { $path }
not-found = nicht gefunden
status-footer = YAML-Dateien · Backup in gui-backups

## Bausteinliste
section-snippets = BAUSTEINE
search-hint = Suchen...
col-trigger = Trigger
col-preview = Vorschau
col-type = Typ
col-file = Datei
list-count = { $shown } von { $total } Bausteinen

## Editor
action-reload-yaml = YAML neu laden
action-save-yaml = YAML speichern
label-trigger = Trigger
label-label = Bezeichnung
label-options = Optionen
label-replace = Ersetzung

## Statusmeldungen
status-ready = Bereit
status-errors = ⚠ { $errors }
status-duplicates = { $count } doppelte(r) Trigger
status-loaded = { $count } Baustein(e) geladen · Backups in gui-backups\\
status-editing = Bearbeite „{ $trigger }“ in { $file }
status-new-snippet = Neuer Baustein – Zieldatei wählen
err-no-trigger = Bitte mindestens einen Trigger angeben (z. B. ;sig).
err-trigger-space = Trigger enthalten Leerzeichen – nur bei Regex erlaubt.
collision = { $trigger } (in { $file })
status-collisions = Doppelte Trigger: { $list }
info-collisions =
    Diese Trigger sind schon vergeben:
    { $list }
    Bitte andere Trigger wählen oder in der YAML-Datei prüfen.
status-saved = Gespeichert – Backup in gui-backups\\
status-deleted = Baustein gelöscht – Backup angelegt.
default-snippet-name = Baustein
err-no-file-selected = Keine Datei ausgewählt.
status-yaml-saved = YAML gespeichert – Backup angelegt.
status-yaml-error = Nicht gespeichert: { $error }

## Dialoge
modal-new-file = Neue Datei
modal-config-dir = Konfigurationsordner
modal-delete-snippet = Baustein löschen
modal-delete-file = Datei löschen
modal-duplicates = Doppelte Trigger
modal-info = Hinweis
label-file-name = Dateiname (ohne Endung), z. B. arbeit:
action-create = Anlegen
status-file-created = Datei angelegt.
label-config-path = Vollständiger Pfad zum Espanso-Ordner:
action-apply = Übernehmen
status-config-applied = Konfigurationsordner übernommen.
confirm-delete-snippet = „{ $name }“ wirklich löschen?
confirm-backup = Vorher wird ein Backup angelegt.
action-cancel = Abbrechen
confirm-delete-file = „{ $name }“ wirklich löschen?
confirm-file-inactive = Alle Bausteine dieser Datei sind danach nicht mehr aktiv.
confirm-file-backup = Vorher wird ein Backup in gui-backups angelegt.
status-file-deleted = Datei gelöscht – Backup angelegt.
no-duplicates = Keine doppelten Trigger vorhanden.
duplicate-entry = • { $trigger }: { $places }
action-close = Schließen

## Sprachnamen
lang-de = Deutsch
lang-en = English
lang-fr = Français
lang-it = Italiano
settings-language = Sprache:
