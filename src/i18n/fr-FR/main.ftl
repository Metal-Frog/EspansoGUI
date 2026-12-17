## EspansoGUI (egui) – Français

subtitle = extraits de texte locaux
language-tooltip = Choisir la langue

## Onglets du ruban
tab-file = Fichier
tab-start = Accueil
tab-insert = Insertion
tab-view = Affichage

## Ruban
action-new = + Nouveau
action-save = Enregistrer
action-delete = Supprimer
action-refresh = Actualiser
action-duplicates = Vérifier les doublons
action-new-file = Nouveau fichier
action-match-folder = Dossier match
action-backups = Sauvegardes
action-config-dir = Chemin de config
view-snippet = Modifier l'extrait
view-expert = YAML (expert)
label-espanso-config = Configuration Espanso
action-espanso-start = Démarrer Espanso
action-espanso-restart = Recharger Espanso
action-delete-file = Supprimer le fichier

## Dossier et état
section-files = FICHIERS
no-file = Aucun fichier – veuillez en créer un
espanso-path = Espanso : { $path }
not-found = introuvable
status-footer = Fichiers YAML · sauvegarde dans gui-backups

## Liste des extraits
section-snippets = EXTRAITS
search-hint = Rechercher...
col-trigger = Déclencheur
col-preview = Aperçu
col-type = Type
col-file = Fichier
list-count = { $shown } sur { $total } extraits

## Éditeur
action-reload-yaml = Recharger le YAML
action-save-yaml = Enregistrer le YAML
label-trigger = Déclencheur
label-label = Libellé
label-options = Options
label-replace = Remplacement

## Messages d'état
status-ready = Prêt
status-errors = ⚠ { $errors }
status-duplicates = { $count } déclencheur(s) en double
status-loaded = { $count } extrait(s) chargé(s) · sauvegardes dans gui-backups\\
status-editing = Modification de « { $trigger } » dans { $file }
status-new-snippet = Nouvel extrait – choisissez un fichier cible
err-no-trigger = Veuillez saisir au moins un déclencheur (p. ex. ;sig).
err-trigger-space = Les déclencheurs contiennent des espaces – autorisé uniquement pour regex.
collision = { $trigger } (dans { $file })
status-collisions = Déclencheurs en double : { $list }
info-collisions =
    Ces déclencheurs sont déjà utilisés :
    { $list }
    Choisissez d'autres déclencheurs ou vérifiez le fichier YAML.
status-saved = Enregistré – sauvegarde dans gui-backups\\
status-deleted = Extrait supprimé – sauvegarde créée.
default-snippet-name = Extrait
err-no-file-selected = Aucun fichier sélectionné.
status-yaml-saved = YAML enregistré – sauvegarde créée.
status-yaml-error = Non enregistré : { $error }

## Dialogues
modal-new-file = Nouveau fichier
modal-config-dir = Dossier de configuration
modal-delete-snippet = Supprimer l'extrait
modal-delete-file = Supprimer le fichier
modal-duplicates = Déclencheurs en double
modal-info = Information
label-file-name = Nom du fichier (sans extension), p. ex. travail :
action-create = Créer
status-file-created = Fichier créé.
label-config-path = Chemin complet vers le dossier Espanso :
action-apply = Appliquer
status-config-applied = Dossier de configuration appliqué.
confirm-delete-snippet = Supprimer « { $name } » ?
confirm-backup = Une sauvegarde sera créée au préalable.
action-cancel = Annuler
confirm-delete-file = Supprimer « { $name } » ?
confirm-file-inactive = Tous les extraits de ce fichier ne seront plus actifs.
confirm-file-backup = Une sauvegarde dans gui-backups sera créée au préalable.
status-file-deleted = Fichier supprimé – sauvegarde créée.
no-duplicates = Aucun déclencheur en double.
duplicate-entry = • { $trigger } : { $places }
action-close = Fermer

## Noms des langues
lang-de = Deutsch
lang-en = English
lang-fr = Français
lang-it = Italiano
settings-language = Langue :
