//! User-visible copy for the studio and the instrument editor.
//!
//! English, French, Dutch, and German. Each key is one `catalog!` entry with
//! all four languages. Omitting a language fails to compile. Empty copy and
//! mismatched `{placeholders}` fail `cargo test -p aprint-studio i18n`.
//!
//! The product name, note names (`C5`), file extensions, and stored codes
//! (`INPROGRESS`, `ALL`, `DEFAULT`) stay as they are. Millimetres stay `mm`.
//!
//! The chosen language is a user preference. This module stores it for the
//! process in [`LANGUAGE`]. The preferences file stores [`Language::code`].

use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui;

/// Process-local language. Preferences store [`Language::code`], not this number.
static LANGUAGE: AtomicU8 = AtomicU8::new(Language::English as u8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Language {
    English = 0,
    French = 1,
    Dutch = 2,
    German = 3,
}

impl Language {
    pub const ALL: [Language; 4] = [
        Language::English,
        Language::French,
        Language::Dutch,
        Language::German,
    ];

    /// Stable `--language` and preferences codes, in [`Language::ALL`] order.
    pub const CODES: [&str; 4] = ["en", "fr", "nl", "de"];

    /// The language's own name, in the language picker.
    pub fn endonym(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::French => "Français",
            Language::Dutch => "Nederlands",
            Language::German => "Deutsch",
        }
    }

    /// Code stored in preferences and accepted by `--language`.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::French => "fr",
            Language::Dutch => "nl",
            Language::German => "de",
        }
    }

    pub fn from_code_str(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Language::English),
            "fr" => Some(Language::French),
            "nl" => Some(Language::Dutch),
            "de" => Some(Language::German),
            _ => None,
        }
    }

    /// Language of a BCP 47 tag such as `fr-FR` or `nl`. The region is ignored.
    pub fn from_locale(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next().unwrap_or(tag);
        if primary.is_empty() {
            return None;
        }
        Self::from_code_str(&primary.to_ascii_lowercase())
    }

    /// First tag in `tags` that names English, French, Dutch, or German.
    pub fn from_locales<'a>(tags: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        tags.into_iter().find_map(Self::from_locale)
    }

    /// In-memory code for [`LANGUAGE`]. A number other than 1, 2, or 3 is English.
    fn from_code(code: u8) -> Self {
        match code {
            1 => Language::French,
            2 => Language::Dutch,
            3 => Language::German,
            _ => Language::English,
        }
    }
}

pub fn language() -> Language {
    Language::from_code(LANGUAGE.load(Ordering::Relaxed))
}

/// Sets the interface language and remembers it once a session has started.
pub fn set_language(language: Language) {
    store_language(language);
    crate::preferences::persist_language(language);
}

pub(crate) fn store_language(language: Language) {
    LANGUAGE.store(language as u8, Ordering::Relaxed);
}

pub fn t() -> &'static Text {
    text(language())
}

pub fn text(language: Language) -> &'static Text {
    match language {
        Language::English => &EN,
        Language::French => &FR,
        Language::Dutch => &NL,
        Language::German => &DE,
    }
}

/// Replaces `{name}` tokens. A missing token is left as written.
pub fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in pairs {
        let token = format!("{{{key}}}");
        out = out.replace(&token, value);
    }
    out
}

/// Language submenu. The label follows the current language.
pub fn language_menu(ui: &mut egui::Ui) {
    let current = language();
    let label = crate::icons::labeled(ui, crate::icons::LANGUAGE, t().menu_language);
    ui.menu_button(label, |ui| {
        for language in Language::ALL {
            if ui
                .selectable_label(current == language, language.endonym())
                .clicked()
            {
                set_language(language);
                ui.ctx().request_repaint();
            }
        }
    });
}

macro_rules! catalog {
    ($(
        $key:ident: {
            en: $en:literal,
            fr: $fr:literal,
            nl: $nl:literal,
            de: $de:literal
        }
    )*) => {
        #[allow(dead_code)]
        pub struct Text {
            $(pub $key: &'static str,)*
        }

        static EN: Text = Text { $($key: $en,)* };
        static FR: Text = Text { $($key: $fr,)* };
        static NL: Text = Text { $($key: $nl,)* };
        static DE: Text = Text { $($key: $de,)* };

        #[cfg_attr(not(test), allow(dead_code))]
        const ROWS: &[(&str, &str, &str, &str)] = &[
            $( ($en, $fr, $nl, $de), )*
        ];
    };
}

catalog! {
    menu_file: { en: "File", fr: "Fichier", nl: "Bestand", de: "Datei" }
    menu_edit: { en: "Edit", fr: "Édition", nl: "Bewerken", de: "Bearbeiten" }
    menu_view: { en: "View", fr: "Affichage", nl: "Beeld", de: "Ansicht" }
    menu_tools: { en: "Tools", fr: "Outils", nl: "Gereedschap", de: "Werkzeuge" }
    menu_language: { en: "Language", fr: "Langue", nl: "Taal", de: "Sprache" }
    menu_about: { en: "About", fr: "À propos", nl: "Over", de: "Über" }
    about_help: { en: "Help", fr: "Aide", nl: "Hulp", de: "Hilfe" }
    web_online_limited: { en: "This online version is limited.", fr: "Cette version en ligne est limitée.", nl: "Deze onlineversie is beperkt.", de: "Diese Online-Version ist eingeschränkt." }
    web_download_full: { en: "Download the full version", fr: "Télécharger la version complète", nl: "De volledige versie downloaden", de: "Die Vollversion herunterladen" }
    splash_generation: { en: "A new generation, tested and built with AI.", fr: "Une nouvelle génération, testée et réalisée avec l'IA.", nl: "Een nieuwe generatie, getest en gebouwd met AI.", de: "Eine neue Generation, mit KI getestet und gebaut." }
    splash_brand_version: { en: "Brand and version", fr: "Marque et version", nl: "Merk en versie", de: "Marke und Version" }
    splash_creator: { en: "Original creator: Patrice Freydiere", fr: "Créateur d'origine : Patrice Freydiere", nl: "Oorspronkelijke maker: Patrice Freydiere", de: "Ursprünglicher Schöpfer: Patrice Freydiere" }

    file_new_book: { en: "New book…", fr: "Nouveau carton d'orgue…", nl: "Nieuw boek…", de: "Neues Buch…" }
    file_import_midi: { en: "Import MIDI…", fr: "Importer un MIDI…", nl: "MIDI importeren…", de: "MIDI importieren…" }
    file_open_book: { en: "Open book…", fr: "Ouvrir un carton d'orgue…", nl: "Boek openen…", de: "Buch öffnen…" }
    file_open_recent_book: { en: "Open recent book…", fr: "Ouvrir un carton d'orgue récent…", nl: "Recent boek openen…", de: "Zuletzt geöffnetes Buch öffnen…" }
    recent_empty_books: { en: "No recent books.", fr: "Aucun carton d'orgue récent.", nl: "Geen recente boeken.", de: "Keine zuletzt geöffneten Bücher." }
    recent_missing: { en: "That path is no longer there.", fr: "Ce chemin n'existe plus.", nl: "Dat pad bestaat niet meer.", de: "Dieser Pfad ist nicht mehr vorhanden." }
    file_save: { en: "Save", fr: "Enregistrer", nl: "Opslaan", de: "Speichern" }
    file_save_as: { en: "Save as…", fr: "Enregistrer sous…", nl: "Opslaan als…", de: "Speichern unter…" }
    file_close: { en: "Close", fr: "Fermer", nl: "Sluiten", de: "Schließen" }
    close_book: { en: "Close this book", fr: "Fermer ce carton d'orgue", nl: "Dit boek sluiten", de: "Dieses Buch schließen" }
    close_book_unsaved: { en: "{name} has unsaved edits.", fr: "{name} a des modifications non enregistrées.", nl: "{name} heeft niet-opgeslagen wijzigingen.", de: "{name} hat ungespeicherte Änderungen." }
    close_discard: { en: "Discard", fr: "Abandonner", nl: "Verwerpen", de: "Verwerfen" }
    file_save_2010: { en: "Save as 2010…", fr: "Enregistrer au format 2010…", nl: "Opslaan als 2010…", de: "Als 2010 speichern…" }
    file_open_folder: { en: "Open instrument folder…", fr: "Ouvrir un dossier d'instruments…", nl: "Instrumentmap openen…", de: "Instrumentordner öffnen…" }
    file_open_recent_folder: { en: "Open recent instrument folder…", fr: "Ouvrir un dossier d'instruments récent…", nl: "Recente instrumentmap openen…", de: "Zuletzt geöffneten Instrumentordner öffnen…" }
    recent_empty_folders: { en: "No recent instrument folders.", fr: "Aucun dossier d'instruments récent.", nl: "Geen recente instrumentmappen.", de: "Keine zuletzt geöffneten Instrumentordner." }
    file_restore_scales: { en: "Restore shipped scales", fr: "Restaurer les gammes fournies", nl: "Meegeleverde schalen herstellen", de: "Mitgelieferte Skalen wiederherstellen" }
    file_preferences: { en: "Preferences…", fr: "Préférences…", nl: "Voorkeuren…", de: "Einstellungen…" }
    file_export_wav: { en: "Export WAV…", fr: "Exporter en WAV…", nl: "WAV exporteren…", de: "WAV exportieren…" }
    file_export_ogg: { en: "Export Ogg…", fr: "Exporter en Ogg…", nl: "Ogg exporteren…", de: "Ogg exportieren…" }
    file_export_movie: { en: "Export movie…", fr: "Exporter un film…", nl: "Film exporteren…", de: "Film exportieren…" }
    file_export_movie_hover: { en: "A film of the book scrolling while it plays. An MP4 is AV1 and Opus. A MOV is JPEG frames and uncompressed sound.", fr: "Un film du carton d'orgue qui défile pendant qu'il joue. Un MP4 est de l'AV1 et de l'Opus. Un MOV est des images JPEG et un son non compressé.", nl: "Een film van het boek dat voorbijschuift terwijl het speelt. Een MP4 is AV1 en Opus. Een MOV is JPEG-beelden en ongecomprimeerd geluid.", de: "Ein Film des Buchs, das vorbeiläuft, während es spielt. Eine MP4 ist AV1 und Opus. Eine MOV ist JPEG-Bilder und unkomprimierter Ton." }
    file_export_pdf: { en: "Export PDF…", fr: "Exporter en PDF…", nl: "PDF exporteren…", de: "PDF exportieren…" }
    file_export_pdf_hover: { en: "The printed book, one page per slice, at 100%, so the sheet can be punched.", fr: "Le carton d'orgue imprimé, une page par tranche, à 100 %, pour pouvoir perforer la feuille.", nl: "Het gedrukte boek, één pagina per stuk, op 100%, zodat het vel geponst kan worden.", de: "Das gedruckte Buch, eine Seite pro Abschnitt, bei 100 %, damit der Bogen gestanzt werden kann." }
    dialog_export_wav: { en: "Export WAV", fr: "Exporter en WAV", nl: "WAV exporteren", de: "WAV exportieren" }
    dialog_export_ogg: { en: "Export Ogg", fr: "Exporter en Ogg", nl: "Ogg exporteren", de: "Ogg exportieren" }
    dialog_export_movie: { en: "Export movie", fr: "Exporter un film", nl: "Film exporteren", de: "Film exportieren" }
    dialog_export_pdf: { en: "Export PDF", fr: "Exporter en PDF", nl: "PDF exporteren", de: "PDF exportieren" }
    filter_ogg: { en: "Ogg", fr: "Ogg", nl: "Ogg", de: "Ogg" }
    filter_mp4: { en: "MP4", fr: "MP4", nl: "MP4", de: "MP4" }
    filter_mov: { en: "MOV", fr: "MOV", nl: "MOV", de: "MOV" }
    filter_pdf: { en: "PDF", fr: "PDF", nl: "PDF", de: "PDF" }
    exporting: { en: "Exporting…", fr: "Export…", nl: "Exporteren…", de: "Exportieren…" }
    export_percent: { en: "{n}%", fr: "{n} %", nl: "{n}%", de: "{n} %" }
    export_cancel: { en: "Cancel", fr: "Annuler", nl: "Annuleren", de: "Abbrechen" }
    export_cancel_hover: { en: "Stop this export before the file is written.", fr: "Arrêter cet export avant d'écrire le fichier.", nl: "Stop deze export voordat het bestand wordt geschreven.", de: "Diesen Export stoppen, bevor die Datei geschrieben wird." }
    export_cancel_pending: { en: "Stopping after the current frame.", fr: "Arrêt après l'image en cours.", nl: "Stoppen na het huidige beeld.", de: "Stopp nach dem aktuellen Bild." }
    export_cancelling: { en: "Cancelling…", fr: "Annulation…", nl: "Annuleren…", de: "Wird abgebrochen…" }
    export_cancelled: { en: "Export cancelled.", fr: "Export annulé.", nl: "Export geannuleerd.", de: "Export abgebrochen." }
    exported_path: { en: "Exported {path}.", fr: "Exporté : {path}.", nl: "Geëxporteerd: {path}.", de: "Exportiert: {path}." }
    could_not_export: { en: "Could not export: {err}", fr: "Impossible d'exporter : {err}", nl: "Kan niet exporteren: {err}", de: "Konnte nicht exportieren: {err}" }
    movie_title: { en: "Export movie", fr: "Exporter un film", nl: "Film exporteren", de: "Film exportieren" }
    movie_picture: { en: "Picture", fr: "Image", nl: "Beeld", de: "Bild" }
    movie_picture_hint: { en: "Width and height, in pixels. An MP4 needs even numbers. The film runs for the book, then 3 seconds.", fr: "Largeur et hauteur, en pixels. Un MP4 demande des nombres pairs. Le film dure le carton d'orgue, puis 3 secondes.", nl: "Breedte en hoogte, in pixels. Een MP4 vraagt even getallen. De film duurt het boek, en daarna 3 seconden.", de: "Breite und Höhe, in Pixeln. Eine MP4 braucht gerade Zahlen. Der Film dauert das Buch, und danach 3 Sekunden." }
    movie_width: { en: "Width", fr: "Largeur", nl: "Breedte", de: "Breite" }
    movie_height: { en: "Height", fr: "Hauteur", nl: "Hoogte", de: "Höhe" }
    movie_layers: { en: "Layers", fr: "Calques", nl: "Lagen", de: "Ebenen" }
    movie_layers_hint: { en: "What is drawn on the book.", fr: "Ce qui est dessiné sur le carton d'orgue.", nl: "Wat op het boek wordt getekend.", de: "Was auf dem Buch gezeichnet wird." }
    layer_ruler: { en: "Time ruler", fr: "Règle de temps", nl: "Tijdliniaal", de: "Zeitlineal" }
    layer_tracks: { en: "Track lines", fr: "Lignes de piste", nl: "Spoorlijnen", de: "Spurlinien" }
    layer_stops: { en: "Pipe-stop colors", fr: "Couleurs de jeu", nl: "Registerkleuren", de: "Registerfarben" }
    layer_markers: { en: "Markers", fr: "Marqueurs", nl: "Markeringen", de: "Markierungen" }
    layer_barlines: { en: "Barlines", fr: "Barres de mesure", nl: "Maatstrepen", de: "Taktstriche" }
    layer_tempo: { en: "Tempo", fr: "Tempo", nl: "Tempo", de: "Tempo" }
    layer_registration: { en: "Registration", fr: "Registration", nl: "Registratie", de: "Registrierung" }
    layer_errors: { en: "Errors", fr: "Erreurs", nl: "Fouten", de: "Fehler" }
    export_button: { en: "Export", fr: "Exporter", nl: "Exporteren", de: "Exportieren" }
    pdf_title: { en: "Export PDF", fr: "Exporter en PDF", nl: "PDF exporteren", de: "PDF exportieren" }
    pdf_page: { en: "Page", fr: "Page", nl: "Pagina", de: "Seite" }
    pdf_page_hint: { en: "One page is one slice of the book, at 100%, continuing where the previous page stopped. The sheet can be punched.", fr: "Une page est une tranche du carton d'orgue, à 100 %, qui reprend là où la page précédente s'arrête. La feuille peut être perforée.", nl: "Een pagina is een stuk van het boek, op 100%, en gaat verder waar de vorige pagina stopte. Het vel kan geponst worden.", de: "Eine Seite ist ein Abschnitt des Buchs, bei 100 %, und setzt dort fort, wo die vorige Seite aufhörte. Der Bogen kann gestanzt werden." }
    pdf_paper: { en: "Paper", fr: "Papier", nl: "Papier", de: "Papier" }
    pdf_orientation: { en: "Orientation", fr: "Orientation", nl: "Afdrukstand", de: "Ausrichtung" }
    pdf_portrait: { en: "Portrait", fr: "Portrait", nl: "Staand", de: "Hochformat" }
    pdf_landscape: { en: "Landscape", fr: "Paysage", nl: "Liggend", de: "Querformat" }
    pdf_pages: { en: "Pages: {count}. Each page is {span} mm of the book.", fr: "Pages : {count}. Chaque page fait {span} mm du carton d'orgue.", nl: "Pagina's: {count}. Elke pagina is {span} mm van het boek.", de: "Seiten: {count}. Jede Seite ist {span} mm des Buchs." }
    pdf_real: { en: "100%. 1 mm on the page is 1 mm of the book.", fr: "100 %. 1 mm sur la page est 1 mm du carton d'orgue.", nl: "100%. 1 mm op de pagina is 1 mm van het boek.", de: "100 %. 1 mm auf der Seite ist 1 mm des Buchs." }
    pdf_too_wide: { en: "The book is {width} mm across and this page has {usable} mm. The PDF stays at 100% so it can be punched. Use a taller page: {formats}.", fr: "Le carton d'orgue fait {width} mm de large et cette page n'en offre que {usable} mm. Le PDF reste à 100 % pour pouvoir être perforé. Prenez une page plus haute : {formats}.", nl: "Het boek is {width} mm breed en deze pagina heeft {usable} mm. De PDF blijft op 100% zodat hij geponst kan worden. Gebruik een hogere pagina: {formats}.", de: "Das Buch ist {width} mm breit und diese Seite hat {usable} mm. Das PDF bleibt bei 100 %, damit es gestanzt werden kann. Nehmen Sie eine höhere Seite: {formats}." }
    pdf_too_wide_none: { en: "The book is {width} mm across and this page has {usable} mm. The PDF stays at 100% so it can be punched. No A4, A3, or Letter page is tall enough. The page must be at least {need} mm tall.", fr: "Le carton d'orgue fait {width} mm de large et cette page n'en offre que {usable} mm. Le PDF reste à 100 % pour pouvoir être perforé. Aucune page A4, A3 ou Letter n'est assez haute. La page doit faire au moins {need} mm de haut.", nl: "Het boek is {width} mm breed en deze pagina heeft {usable} mm. De PDF blijft op 100% zodat hij geponst kan worden. Geen A4-, A3- of Letter-pagina is hoog genoeg. De pagina moet minstens {need} mm hoog zijn.", de: "Das Buch ist {width} mm breit und diese Seite hat {usable} mm. Das PDF bleibt bei 100 %, damit es gestanzt werden kann. Keine A4-, A3- oder Letter-Seite ist hoch genug. Die Seite muss mindestens {need} mm hoch sein." }
    pdf_unusable: { en: "This page cannot hold the book: {err}", fr: "Cette page ne peut pas contenir le carton d'orgue : {err}", nl: "Deze pagina kan het boek niet bevatten: {err}", de: "Diese Seite kann das Buch nicht fassen: {err}" }
    pdf_page_label: { en: "Page {n}", fr: "Page {n}", nl: "Pagina {n}", de: "Seite {n}" }
    pdf_next_page: { en: "<- Page {n}", fr: "<- Page {n}", nl: "<- Pagina {n}", de: "<- Seite {n}" }
    pdf_file: { en: "File", fr: "Fichier", nl: "Bestand", de: "Datei" }

    edit_undo: { en: "Undo", fr: "Annuler", nl: "Ongedaan maken", de: "Rückgängig" }
    edit_redo: { en: "Redo", fr: "Rétablir", nl: "Opnieuw", de: "Wiederholen" }
    edit_select_all: { en: "Select all", fr: "Tout sélectionner", nl: "Alles selecteren", de: "Alles auswählen" }
    edit_delete: { en: "Delete selection", fr: "Supprimer la sélection", nl: "Selectie verwijderen", de: "Auswahl löschen" }
    edit_copy: { en: "Copy", fr: "Copier", nl: "Kopiëren", de: "Kopieren" }
    edit_paste: { en: "Paste", fr: "Coller", nl: "Plakken", de: "Einfügen" }
    edit_merge: { en: "Merge overlaps", fr: "Fusionner les chevauchements", nl: "Overlappingen samenvoegen", de: "Überlappungen zusammenführen" }
    edit_transpose: { en: "Transpose…", fr: "Transposer…", nl: "Transponeren…", de: "Transponieren…" }

    tools_instrument: { en: "Instrument editor…", fr: "Éditeur d'instrument…", nl: "Instrumentbewerker…", de: "Instrumenteditor…" }
    tools_model_editor: { en: "Model Editor", fr: "Éditeur de modèle", nl: "Modelbewerker", de: "Modelleditor" }
    tools_recognition: { en: "Recognition", fr: "Reconnaissance", nl: "Herkenning", de: "Erkennung" }
    tools_scripts: { en: "Script", fr: "Script", nl: "Script", de: "Skript" }
    tools_lua_tools: { en: "Lua tools", fr: "Outils Lua", nl: "Lua-gereedschap", de: "Lua-Werkzeuge" }
    tool_pick: { en: "Choose a tool, or press New.", fr: "Choisissez un outil, ou appuyez sur Nouveau.", nl: "Kies een gereedschap, of druk op Nieuw.", de: "Wählen Sie ein Werkzeug, oder drücken Sie Neu." }
    tool_use_hint: { en: "Use loads this Lua onto the book. The canvas then calls the tool.", fr: "Utiliser charge ce Lua sur le carton d'orgue. Le canevas appelle ensuite l'outil.", nl: "Gebruiken laadt deze Lua op het boek. Het canvas roept daarna het gereedschap aan.", de: "Verwenden lädt dieses Lua auf das Buch. Die Fläche ruft danach das Werkzeug auf." }
    tool_find: { en: "Find", fr: "Chercher", nl: "Zoeken", de: "Suchen" }
    tool_find_none: { en: "No tool has this name.", fr: "Aucun outil n'a ce nom.", nl: "Geen gereedschap heeft deze naam.", de: "Kein Werkzeug hat diesen Namen." }
    tool_none: { en: "No tools are stored yet.", fr: "Aucun outil n'est encore enregistré.", nl: "Er is nog geen gereedschap opgeslagen.", de: "Es ist noch kein Werkzeug gespeichert." }
    tool_new_name: { en: "New tool", fr: "Nouvel outil", nl: "Nieuw gereedschap", de: "Neues Werkzeug" }
    tool_use: { en: "Use", fr: "Utiliser", nl: "Gebruiken", de: "Verwenden" }
    tool_delete_confirm: { en: "Delete this tool?", fr: "Supprimer cet outil ?", nl: "Dit gereedschap verwijderen?", de: "Dieses Werkzeug löschen?" }
    tool_overwrite_ask: { en: "A tool named {name} is already saved. Save again to overwrite it.", fr: "Un outil nommé {name} est déjà enregistré. Enregistrez à nouveau pour l'écraser.", nl: "Een gereedschap met de naam {name} is al opgeslagen. Sla opnieuw op om het te overschrijven.", de: "Ein Werkzeug namens {name} ist bereits gespeichert. Speichern Sie erneut, um es zu überschreiben." }
    tool_rename_overwrite: { en: "A tool named {name} is already saved. Rename again to overwrite it.", fr: "Un outil nommé {name} est déjà enregistré. Renommez à nouveau pour l'écraser.", nl: "Een gereedschap met de naam {name} is al opgeslagen. Hernoem opnieuw om het te overschrijven.", de: "Ein Werkzeug namens {name} ist bereits gespeichert. Benennen Sie erneut um, um es zu überschreiben." }
    tool_saved_status: { en: "Saved {name}.", fr: "Enregistré : {name}.", nl: "Opgeslagen: {name}.", de: "Gespeichert: {name}." }
    tool_deleted: { en: "Deleted {name}.", fr: "Supprimé : {name}.", nl: "Verwijderd: {name}.", de: "Gelöscht: {name}." }
    tool_could_not: { en: "Could not save the tool: {err}", fr: "Impossible d'enregistrer l'outil : {err}", nl: "Het gereedschap opslaan is mislukt: {err}", de: "Das Werkzeug konnte nicht gespeichert werden: {err}" }
    tool_could_not_rename: { en: "Could not rename the tool: {err}", fr: "Impossible de renommer l'outil : {err}", nl: "Het gereedschap hernoemen is mislukt: {err}", de: "Das Werkzeug konnte nicht umbenannt werden: {err}" }
    tool_read_failed: { en: "Could not read the tool: {err}", fr: "Impossible de lire l'outil : {err}", nl: "Het gereedschap lezen is mislukt: {err}", de: "Das Werkzeug konnte nicht gelesen werden: {err}" }
    tool_list_failed: { en: "Could not list tools: {err}", fr: "Impossible de lister les outils : {err}", nl: "Gereedschap tonen is mislukt: {err}", de: "Werkzeuge konnten nicht aufgelistet werden: {err}" }
    tool_loaded: { en: "Using {name}.", fr: "Outil : {name}.", nl: "Gereedschap: {name}.", de: "Werkzeug: {name}." }
    tool_failed: { en: "The tool failed: {err}", fr: "L'outil a échoué : {err}", nl: "Het gereedschap is mislukt: {err}", de: "Das Werkzeug ist fehlgeschlagen: {err}" }
    tool_lua_hint: { en: "A Lua tool. The canvas calls its pointer and key functions.", fr: "Un outil Lua. Le canevas appelle ses fonctions de pointeur et de touches.", nl: "Een Lua-gereedschap. Het canvas roept de aanwijzer- en toetsfuncties aan.", de: "Ein Lua-Werkzeug. Die Fläche ruft seine Zeiger- und Tastenfunktionen auf." }
    tools_assistant: { en: "Assistant", fr: "Assistant", nl: "Assistent", de: "Assistent" }
    tools_assistant_hover: { en: "Shows or hides the assistant.", fr: "Affiche ou masque l'assistant.", nl: "Toont of verbergt de assistent.", de: "Zeigt oder verbirgt den Assistenten." }
    script_pick: { en: "Choose a script, or press New.", fr: "Choisissez un script, ou appuyez sur Nouveau.", nl: "Kies een script, of druk op Nieuw.", de: "Wählen Sie ein Skript, oder drücken Sie Neu." }
    script_run_hint: { en: "Run applies the change to the open book, as one undo.", fr: "Exécuter applique le changement au carton d'orgue ouvert, en une annulation.", nl: "Uitvoeren past de wijziging toe op het open boek, als één keer ongedaan maken.", de: "Ausführen wendet die Änderung auf das offene Buch an, als ein Rückgängig." }
    script_source: { en: "Source", fr: "Source", nl: "Bron", de: "Quelle" }
    script_find: { en: "Find", fr: "Chercher", nl: "Zoeken", de: "Suchen" }
    script_find_none: { en: "No script has this name.", fr: "Aucun script n'a ce nom.", nl: "Geen script heeft deze naam.", de: "Kein Skript hat diesen Namen." }
    script_edit: { en: "Edit", fr: "Modifier", nl: "Bewerken", de: "Bearbeiten" }
    script_hide_source: { en: "Hide source", fr: "Masquer la source", nl: "Bron verbergen", de: "Quelle ausblenden" }
    script_name: { en: "Name", fr: "Nom", nl: "Naam", de: "Name" }
    script_rename: { en: "Rename", fr: "Renommer", nl: "Hernoemen", de: "Umbenennen" }
    script_rename_hint: { en: "Type a new name, then press Rename.", fr: "Saisissez un nouveau nom, puis appuyez sur Renommer.", nl: "Typ een nieuwe naam en druk op Hernoemen.", de: "Geben Sie einen neuen Namen ein und drücken Sie Umbenennen." }
    script_renamed: { en: "Renamed {from} to {to}.", fr: "Renommé : {from} → {to}.", nl: "Hernoemd: {from} naar {to}.", de: "Umbenannt: {from} in {to}." }
    script_rename_overwrite: { en: "A script named {name} is already saved. Rename again to overwrite it.", fr: "Un script nommé {name} est déjà enregistré. Renommez à nouveau pour l'écraser.", nl: "Een script met de naam {name} is al opgeslagen. Hernoem opnieuw om het te overschrijven.", de: "Ein Skript namens {name} ist bereits gespeichert. Benennen Sie erneut um, um es zu überschreiben." }
    script_could_not_rename: { en: "Could not rename the script: {err}", fr: "Impossible de renommer le script : {err}", nl: "Het script hernoemen is mislukt: {err}", de: "Das Skript konnte nicht umbenannt werden: {err}" }
    script_open_folder: { en: "Open an instrument folder first.", fr: "Ouvrez d'abord un dossier d'instruments.", nl: "Open eerst een instrumentmap.", de: "Öffnen Sie zuerst einen Instrumentordner." }
    script_check: { en: "Check", fr: "Vérifier", nl: "Controleren", de: "Prüfen" }
    script_run: { en: "Run", fr: "Exécuter", nl: "Uitvoeren", de: "Ausführen" }
    script_new: { en: "New", fr: "Nouveau", nl: "Nieuw", de: "Neu" }
    script_new_name: { en: "New script", fr: "Nouveau script", nl: "Nieuw script", de: "Neues Skript" }
    script_delete: { en: "Delete", fr: "Supprimer", nl: "Verwijderen", de: "Löschen" }
    script_delete_confirm: { en: "Delete this script?", fr: "Supprimer ce script ?", nl: "Dit script verwijderen?", de: "Dieses Skript löschen?" }
    script_close: { en: "Close", fr: "Fermer", nl: "Sluiten", de: "Schließen" }
    script_output: { en: "Output", fr: "Sortie", nl: "Uitvoer", de: "Ausgabe" }
    script_compiled: { en: "Compiled.", fr: "Compilé.", nl: "Gecompileerd.", de: "Kompiliert." }
    script_ran: { en: "The script ran.", fr: "Le script a été exécuté.", nl: "Het script is uitgevoerd.", de: "Das Skript wurde ausgeführt." }
    script_replaced: { en: "Replaced {count} holes.", fr: "{count} trous remplacés.", nl: "{count} gaten vervangen.", de: "{count} Löcher ersetzt." }
    script_fields_changed: { en: "The fields changed. Run again to use them.", fr: "Les champs ont changé. Exécutez à nouveau pour les utiliser.", nl: "De velden zijn gewijzigd. Voer opnieuw uit om ze te gebruiken.", de: "Die Felder haben sich geändert. Führen Sie erneut aus, um sie zu verwenden." }
    script_overwrite_ask: { en: "A script named {name} is already saved. Save again to overwrite it.", fr: "Un script nommé {name} est déjà enregistré. Enregistrez à nouveau pour l'écraser.", nl: "Een script met de naam {name} is al opgeslagen. Sla opnieuw op om het te overschrijven.", de: "Ein Skript namens {name} ist bereits gespeichert. Speichern Sie erneut, um es zu überschreiben." }
    script_saved_status: { en: "Saved {name}.", fr: "Enregistré : {name}.", nl: "Opgeslagen: {name}.", de: "Gespeichert: {name}." }
    script_deleted: { en: "Deleted {name}.", fr: "Supprimé : {name}.", nl: "Verwijderd: {name}.", de: "Gelöscht: {name}." }
    script_compile_failed: { en: "Could not compile: {err}", fr: "Compilation impossible : {err}", nl: "Compileren mislukt: {err}", de: "Kompilieren fehlgeschlagen: {err}" }
    script_run_failed: { en: "Could not run: {err}", fr: "Exécution impossible : {err}", nl: "Uitvoeren mislukt: {err}", de: "Ausführen fehlgeschlagen: {err}" }
    script_could_not: { en: "Could not save the script: {err}", fr: "Impossible d'enregistrer le script : {err}", nl: "Het script opslaan is mislukt: {err}", de: "Das Skript konnte nicht gespeichert werden: {err}" }
    script_read_failed: { en: "Could not read the script: {err}", fr: "Impossible de lire le script : {err}", nl: "Het script lezen is mislukt: {err}", de: "Das Skript konnte nicht gelesen werden: {err}" }
    script_list_failed: { en: "Could not list scripts: {err}", fr: "Impossible de lister les scripts : {err}", nl: "Scripts tonen is mislukt: {err}", de: "Skripte konnten nicht aufgelistet werden: {err}" }
    script_need_integer: { en: "{name} needs a whole number.", fr: "{name} doit être un nombre entier.", nl: "{name} moet een geheel getal zijn.", de: "{name} muss eine ganze Zahl sein." }
    script_need_decimal: { en: "{name} needs a number.", fr: "{name} doit être un nombre.", nl: "{name} moet een getal zijn.", de: "{name} muss eine Zahl sein." }
    script_need_instrument: { en: "{name} needs an instrument.", fr: "{name} doit indiquer un instrument.", nl: "{name} heeft een instrument nodig.", de: "{name} braucht ein Instrument." }
    script_instrument_empty: { en: "Choose", fr: "Choisir", nl: "Kiezen", de: "Wählen" }
    script_stopped: { en: "Stopped. The book was not changed.", fr: "Arrêté. Le carton d'orgue n'a pas été modifié.", nl: "Gestopt. Het boek is niet gewijzigd.", de: "Gestoppt. Das Buch wurde nicht geändert." }
    script_timed_out: { en: "The script ran for more than 5 seconds. The book was not changed.", fr: "Le script a duré plus de 5 secondes. Le carton d'orgue n'a pas été modifié.", nl: "Het script duurde meer dan 5 seconden. Het boek is niet gewijzigd.", de: "Das Skript lief länger als 5 Sekunden. Das Buch wurde nicht geändert." }
    script_book_changed: { en: "The book changed while the script ran, so the edit was not applied.", fr: "Le carton d'orgue a changé pendant l'exécution, donc la modification n'a pas été appliquée.", nl: "Het boek is gewijzigd tijdens het uitvoeren, dus de bewerking is niet toegepast.", de: "Das Buch hat sich während der Ausführung geändert, daher wurde die Änderung nicht angewendet." }
    view_fit: { en: "Fit", fr: "Ajuster", nl: "Passend", de: "Einpassen" }
    view_reference_edge: { en: "Reference edge", fr: "Talon", nl: "Referentierand", de: "Referenzkante" }
    view_reference_edge_hover: { en: "Shows the reference edge at the start of the book, on the bottom when the scale is inverted.", fr: "Montre le talon au début du carton d'orgue, en bas quand la gamme est inversée.", nl: "Toont de referentierand aan het begin van het boek, onderaan als de schaal omgekeerd is.", de: "Zeigt die Referenzkante am Anfang des Buchs, unten wenn die Skala umgekehrt ist." }
    reference_mark: { en: "Reference", fr: "Talon", nl: "Referentie", de: "Referenz" }
    view_color_stop: { en: "Color by pipe stop", fr: "Couleur par jeu", nl: "Kleur per register", de: "Farbe nach Register" }
    view_color_pitch: { en: "Color by pitch", fr: "Couleur par hauteur", nl: "Kleur per toonhoogte", de: "Farbe nach Tonhöhe" }
    view_score: { en: "Score", fr: "Partition", nl: "Partituur", de: "Partitur" }
    view_score_hover: { en: "Shows the staff score under the carton.", fr: "Montre la partition en portées sous le carton d'orgue.", nl: "Toont de notenbalk-partituur onder het boek.", de: "Zeigt die Notensystem-Partitur unter dem Buch." }
    score_fold: { en: "Fold", fr: "Replier", nl: "Invouwen", de: "Einklappen" }
    score_fold_hover: { en: "Folds the score and leaves the title.", fr: "Replie la partition et laisse le titre.", nl: "Vouwt de partituur in en laat de titel staan.", de: "Klappt die Partitur ein und lässt den Titel stehen." }
    score_unfold: { en: "Unfold", fr: "Déplier", nl: "Uitvouwen", de: "Ausklappen" }
    score_unfold_hover: { en: "Shows the staff score again.", fr: "Montre à nouveau la partition en portées.", nl: "Toont de notenbalk-partituur opnieuw.", de: "Zeigt die Notensystem-Partitur wieder." }
    score_hint: { en: "Same holes as the carton, drawn on staves. Select a note to select the hole.", fr: "Les mêmes trous que le carton, dessinés en portées. Choisissez une note pour sélectionner le trou.", nl: "Dezelfde gaten als het boek, getekend op notenbalken. Kies een noot om het gat te selecteren.", de: "Dieselben Löcher wie auf dem Buch, auf Notensystemen gezeichnet. Wählen Sie eine Note, um das Loch zu wählen." }
    score_empty: { en: "No staff to draw. The carton is unchanged.", fr: "Aucune portée à dessiner. Le carton d'orgue est inchangé.", nl: "Geen notenbalk om te tekenen. Het boek blijft ongewijzigd.", de: "Kein Notensystem zu zeichnen. Das Buch bleibt unverändert." }
    score_note_explain: { en: "{note}, {nuance}, hole {mm} mm.", fr: "{note}, {nuance}, trou {mm} mm.", nl: "{note}, {nuance}, gat {mm} mm.", de: "{note}, {nuance}, Loch {mm} mm." }
    nuance_picked: { en: "picked note", fr: "note piquée", nl: "korte noot", de: "kurze Note" }
    nuance_held: { en: "held note", fr: "note tenue", nl: "aangehouden noot", de: "gehaltene Note" }
    nuance_plain: { en: "ordinary note", fr: "note ordinaire", nl: "gewone noot", de: "gewöhnliche Note" }
    nuance_octave: { en: "Octave doubling.", fr: "Doublement à l'octave.", nl: "Octaaverdubbeling.", de: "Oktavverdoppelung." }
    score_select_note: { en: "Select a note to read its nuance.", fr: "Choisissez une note pour lire sa nuance.", nl: "Kies een noot om haar nuance te lezen.", de: "Wählen Sie eine Note, um ihre Nuance zu lesen." }
    score_register_explain: { en: "Register {name}.", fr: "Registre {name}.", nl: "Register {name}.", de: "Register {name}." }
    score_octave_up: { en: "Octave up", fr: "Octave aiguë", nl: "Octaaf omhoog", de: "Oktave höher" }
    score_octave_down: { en: "Octave down", fr: "Octave grave", nl: "Octaaf omlaag", de: "Oktave tiefer" }
    score_pick: { en: "Pick notes", fr: "Notes piquées", nl: "Korte noten", de: "Kurze Noten" }
    score_ligature: { en: "Ligature", fr: "Liaisons", nl: "Bindingen", de: "Bindungen" }
    score_need_book: { en: "Open a book to arrange the score.", fr: "Ouvrez un carton d'orgue pour arranger la partition.", nl: "Open een boek om de partituur te arrangeren.", de: "Öffnen Sie ein Buch, um die Partitur zu arrangieren." }
    score_octave_done: { en: "Added {n} octave holes.", fr: "{n} trous d'octave ajoutés.", nl: "{n} octaafgaten toegevoegd.", de: "{n} Oktavlöcher hinzugefügt." }
    score_octave_missing: { en: "Added {n} octave holes. {missing} had no track.", fr: "{n} trous d'octave ajoutés. {missing} n'avaient pas de piste.", nl: "{n} octaafgaten toegevoegd. {missing} hadden geen spoor.", de: "{n} Oktavlöcher hinzugefügt. {missing} hatten keine Spur." }
    score_pick_done: { en: "Picked {n} notes.", fr: "{n} notes piquées.", nl: "{n} korte noten.", de: "{n} kurze Noten." }
    score_ligature_done: { en: "Joined {n} notes.", fr: "{n} notes liées.", nl: "{n} noten verbonden.", de: "{n} Noten gebunden." }
    score_pick_short: { en: "The pick is shorter than the scale minimum. Use at least {min} mm.", fr: "La note piquée est plus courte que le minimum de la gamme. Utilisez au moins {min} mm.", nl: "De korte noot is korter dan het schaalminimum. Gebruik minstens {min} mm.", de: "Die kurze Note ist kürzer als das Skalenminimum. Verwenden Sie mindestens {min} mm." }
    score_nothing: { en: "No note hole changed.", fr: "Aucun trou de note n'a changé.", nl: "Geen nootgat is gewijzigd.", de: "Kein Notenloch wurde geändert." }
    brief_hint: { en: "Title, names, and the arrangement brief stored with the book.", fr: "Titre, noms et brief d'arrangement enregistrés avec le carton d'orgue.", nl: "Titel, namen en het arrangementbriefje bij het boek.", de: "Titel, Namen und das Arrangement zum Buch." }
    field_description: { en: "Description", fr: "Description", nl: "Beschrijving", de: "Beschreibung" }
    brief_saved: { en: "Book details updated.", fr: "Détails du carton d'orgue mis à jour.", nl: "Boekgegevens bijgewerkt.", de: "Buchangaben aktualisiert." }

    play: { en: "Play", fr: "Jouer", nl: "Afspelen", de: "Abspielen" }
    rewind: { en: "Rewind", fr: "Rembobiner", nl: "Terugspoelen", de: "Zurückspulen" }
    rewound: { en: "At the start.", fr: "Au début.", nl: "Aan het begin.", de: "Am Anfang." }
    rewind_while_playing: { en: "Stop playback to rewind.", fr: "Arrêtez la lecture pour rembobiner.", nl: "Stop het afspelen om terug te spoelen.", de: "Stoppen Sie die Wiedergabe, um zurückzuspulen." }
    stop: { en: "Stop", fr: "Arrêter", nl: "Stoppen", de: "Stopp" }
    play_at_time: { en: "Play at time", fr: "Jouer à l'instant", nl: "Afspelen op tijdstip", de: "Ab Zeitpunkt abspielen" }
    stopped: { en: "Stopped", fr: "Arrêté", nl: "Gestopt", de: "Gestoppt" }
    previewing: { en: "Playing an idea. The book is unchanged.", fr: "Écoute d'une idée. Le carton d'orgue est inchangé.", nl: "Een idee wordt afgespeeld. Het boek is ongewijzigd.", de: "Eine Idee wird abgespielt. Das Buch ist unverändert." }
    guide_banner: { en: "Guide: {name}", fr: "Guide : {name}", nl: "Gids: {name}", de: "Hinweis: {name}" }
    playing: { en: "playing", fr: "lecture", nl: "afspelen", de: "Wiedergabe" }
    preparing_audio: { en: "Preparing audio…", fr: "Préparation du son…", nl: "Geluid voorbereiden…", de: "Ton wird vorbereitet…" }
    preparing_audio_status: { en: "Please wait, playback starts when the audio is ready. Stop cancels it.", fr: "Veuillez patienter, la lecture commence dès que le son est prêt. Arrêter l'annule.", nl: "Even geduld, het afspelen begint zodra het geluid klaar is. Stoppen annuleert het.", de: "Bitte warten, die Wiedergabe beginnt, sobald der Ton bereit ist. Stopp bricht ab." }
    pan: { en: "Pan", fr: "Déplacer", nl: "Schuiven", de: "Verschieben" }
    create: { en: "Create", fr: "Créer", nl: "Maken", de: "Erzeugen" }
    punch: { en: "Punch", fr: "Poinçon", nl: "Pons", de: "Stanze" }
    select: { en: "Select", fr: "Sélection", nl: "Selecteren", de: "Auswählen" }
    select_time: { en: "Time range", fr: "Plage de temps", nl: "Tijdsbereik", de: "Zeitbereich" }
    select_tracks: { en: "Track range", fr: "Plage de pistes", nl: "Spoorbereik", de: "Spurbereich" }
    space: { en: "Space", fr: "Espace", nl: "Ruimte", de: "Abstand" }
    scale_tool: { en: "Scale", fr: "Échelle", nl: "Schalen", de: "Skalieren" }
    zoom_in: { en: "Zoom in", fr: "Zoom avant", nl: "Inzoomen", de: "Vergrößern" }
    zoom_out: { en: "Zoom out", fr: "Zoom arrière", nl: "Uitzoomen", de: "Verkleinern" }
    zoom: { en: "Zoom", fr: "Zoom", nl: "Zoomen", de: "Zoom" }
    zoomed_in: { en: "Zoomed in.", fr: "Zoom avant.", nl: "Ingezoomd.", de: "Vergrößert." }
    zoomed_out: { en: "Zoomed out.", fr: "Zoom arrière.", nl: "Uitgezoomd.", de: "Verkleinert." }
    clear_selection: { en: "Clear selection", fr: "Effacer la sélection", nl: "Selectie wissen", de: "Auswahl aufheben" }

    tool_pan: { en: "Drag to move the view.", fr: "Glissez pour déplacer la vue.", nl: "Sleep om de weergave te verplaatsen.", de: "Ziehen, um die Ansicht zu verschieben." }
    tool_create: { en: "Drag along a track to add a hole. The other button cuts that span. The middle button moves the book.", fr: "Glissez le long d'une piste pour ajouter un trou. L'autre bouton coupe cet intervalle. Le bouton du milieu déplace le carton d'orgue.", nl: "Sleep langs een spoor om een gat toe te voegen. De andere knop knipt dat stuk weg. De middelste knop verplaatst het boek.", de: "Entlang einer Spur ziehen, um ein Loch hinzuzufügen. Die andere Taste schneidet diese Spanne aus. Die mittlere Taste verschiebt das Buch." }
    tool_punch: { en: "Click to punch a hole. The other button fulfills the craft on that span. + and − change the width. The middle button moves the book.", fr: "Cliquez pour perforer un trou. L'autre bouton rebouche cette emprise. + et − changent la largeur. Le bouton du milieu déplace le carton d'orgue.", nl: "Klik om een gat te ponsen. De andere knop dicht dat stuk. + en − wijzigen de breedte. De middelste knop verplaatst het boek.", de: "Klicken, um ein Loch zu stanzen. Die andere Taste schließt diese Spanne. + und − ändern die Breite. Die mittlere Taste verschiebt das Buch." }
    tool_select: { en: "Drag a rectangle around the holes to select. Shift adds, Ctrl removes.", fr: "Glissez un rectangle autour des trous pour les sélectionner. Maj ajoute, Ctrl retire.", nl: "Sleep een rechthoek om de gaten om ze te selecteren. Shift voegt toe, Ctrl haalt weg.", de: "Ein Rechteck um die Löcher ziehen, um sie auszuwählen. Umschalt fügt hinzu, Strg entfernt." }
    tool_select_time: { en: "Drag a time range to select the holes in it. Shift adds, Ctrl removes.", fr: "Glissez une plage de temps pour sélectionner les trous qu'elle contient. Maj ajoute, Ctrl retire.", nl: "Sleep een tijdsbereik om de gaten daarin te selecteren. Shift voegt toe, Ctrl haalt weg.", de: "Einen Zeitbereich ziehen, um die Löcher darin auszuwählen. Umschalt fügt hinzu, Strg entfernt." }
    tool_select_tracks: { en: "Drag across tracks to select every hole on them. Shift adds, Ctrl removes.", fr: "Glissez sur des pistes pour sélectionner tous leurs trous. Maj ajoute, Ctrl retire.", nl: "Sleep over sporen om elk gat daarop te selecteren. Shift voegt toe, Ctrl haalt weg.", de: "Über Spuren ziehen, um jedes Loch darauf auszuwählen. Umschalt fügt hinzu, Strg entfernt." }
    tool_space: { en: "Drag to insert or close a gap. Holes at or after the press move.", fr: "Glissez pour insérer ou fermer un intervalle. Les trous à partir du point pressé se déplacent.", nl: "Sleep om een tussenruimte in te voegen of te sluiten. Gaten op of na het punt schuiven mee.", de: "Ziehen, um eine Lücke einzufügen oder zu schließen. Löcher ab der Druckstelle verschieben sich." }
    tool_scale: { en: "Drag to stretch every hole's start and length.", fr: "Glissez pour étirer le début et la longueur de chaque trou.", nl: "Sleep om het begin en de lengte van elk gat te rekken.", de: "Ziehen, um Anfang und Länge jedes Lochs zu strecken." }
    tool_play_at_time: { en: "Drag along the book to hear the holes open at that time. Release to stop.", fr: "Glissez le long du carton d'orgue pour entendre les trous ouverts à cet instant. Relâchez pour arrêter.", nl: "Sleep langs het boek om de gaten op dat tijdstip te horen. Laat los om te stoppen.", de: "Entlang des Buchs ziehen, um die dort offenen Löcher zu hören. Loslassen zum Stoppen." }
    tool_zoom: { en: "Drag a rectangle to zoom in, or hold Shift to zoom out.", fr: "Glissez un rectangle pour zoomer, ou maintenez Maj pour le zoom arrière.", nl: "Sleep een rechthoek om in te zoomen, of houd Shift ingedrukt om uit te zoomen.", de: "Ein Rechteck ziehen zum Vergrößern, oder Umschalt halten zum Verkleinern." }
    preferences_title: { en: "Preferences", fr: "Préférences", nl: "Voorkeuren", de: "Einstellungen" }
    preferences_labels: { en: "Labels", fr: "Libellés", nl: "Labels", de: "Beschriftungen" }
    preferences_labels_hint: { en: "Hidden labels stay on hover, and menus always keep the word.", fr: "Un libellé masqué reste au survol, et les menus gardent toujours le mot.", nl: "Een verborgen label blijft bij zweven, en menu's houden altijd het woord.", de: "Eine ausgeblendete Beschriftung bleibt beim Darüberfahren, und Menüs behalten immer das Wort." }
    preferences_command_labels: { en: "Show labels on commands", fr: "Afficher les libellés des commandes", nl: "Labels bij opdrachten tonen", de: "Befehlsbeschriftungen anzeigen" }
    preferences_tool_labels: { en: "Show labels on tools", fr: "Afficher les libellés des outils", nl: "Labels bij gereedschap tonen", de: "Werkzeugbeschriftungen anzeigen" }
    preferences_toolbar: { en: "Toolbar", fr: "Barre d'outils", nl: "Werkbalk", de: "Werkzeugleiste" }
    preferences_toolbar_hint: { en: "The File menu keeps these commands.", fr: "Le menu Fichier garde ces commandes.", nl: "Het menu Bestand houdt deze opdrachten.", de: "Das Menü Datei behält diese Befehle." }
    preferences_toolbar_exports: { en: "Show export commands", fr: "Afficher les commandes d'export", nl: "Exportopdrachten tonen", de: "Exportbefehle anzeigen" }
    preferences_startup: { en: "Startup", fr: "Démarrage", nl: "Start", de: "Start" }
    preferences_startup_hint: { en: "Reload the last instrument folder so a book can be heard.", fr: "Recharger le dernier répertoire d'instruments pour pouvoir écouter un carton.", nl: "De laatste instrumentenmap opnieuw laden zodat een boek te horen is.", de: "Den letzten Instrumentenordner erneut laden, damit ein Buch hörbar ist." }
    preferences_reload_last_instrument_folder: { en: "Reload the last instrument folder", fr: "Recharger le dernier répertoire d'instruments", nl: "Laatste instrumentenmap opnieuw laden", de: "Letzten Instrumentenordner erneut laden" }
    preferences_last_instrument_folder: { en: "Last folder: {path}", fr: "Dernier répertoire : {path}", nl: "Laatste map: {path}", de: "Letzter Ordner: {path}" }
    preferences_assistant: { en: "Assistant", fr: "Assistant", nl: "Assistent", de: "Assistent" }
    preferences_assistant_hint: { en: "The assistant stays off until you turn it on and choose a provider.", fr: "L'assistant reste éteint tant que vous ne l'activez pas et ne choisissez pas un fournisseur.", nl: "De assistent blijft uit tot u hem aanzet en een aanbieder kiest.", de: "Der Assistent bleibt aus, bis Sie ihn einschalten und einen Anbieter wählen." }
    preferences_assistant_enable: { en: "Enable the assistant", fr: "Activer l'assistant", nl: "Assistent inschakelen", de: "Assistenten einschalten" }
    preferences_assistant_provider: { en: "Provider", fr: "Fournisseur", nl: "Aanbieder", de: "Anbieter" }
    preferences_assistant_model: { en: "Model", fr: "Modèle", nl: "Model", de: "Modell" }
    preferences_assistant_base_url: { en: "Base URL", fr: "URL de base", nl: "Basis-URL", de: "Basis-URL" }
    preferences_assistant_key: { en: "API key", fr: "Clé API", nl: "API-sleutel", de: "API-Schlüssel" }
    preferences_assistant_key_hint: { en: "The key stays in a separate file, not in the preferences document.", fr: "La clé reste dans un fichier séparé, pas dans le document de préférences.", nl: "De sleutel blijft in een apart bestand, niet in het voorkeurenbestand.", de: "Der Schlüssel bleibt in einer eigenen Datei, nicht in den Einstellungen." }
    preferences_assistant_book: { en: "Send the open book summary", fr: "Envoyer le résumé du carton d'orgue ouvert", nl: "Samenvatting van het open boek sturen", de: "Zusammenfassung des offenen Buchs senden" }
    preferences_assistant_holes: { en: "Send the hole list", fr: "Envoyer la liste des trous", nl: "Gatenlijst sturen", de: "Lochliste senden" }
    preferences_assistant_max_steps: { en: "Action limit", fr: "Limite d'actions", nl: "Actielimiet", de: "Aktionslimit" }
    preferences_assistant_max_steps_hint: { en: "How many tool rounds the assistant may take before it must answer.", fr: "Nombre de tours d'outils que l'assistant peut enchaîner avant de devoir répondre.", nl: "Hoeveel gereedschapsrondes de assistent mag doen voordat hij moet antwoorden.", de: "Wie viele Werkzeugrunden der Assistent ausführen darf, bevor er antworten muss." }
    preferences_mcp: { en: "Access for another assistant", fr: "Accès pour un autre assistant", nl: "Toegang voor een andere assistent", de: "Zugang für einen anderen Assistenten" }
    preferences_mcp_hint: { en: "An assistant on this computer can then read and change the open books, over MCP.", fr: "Un assistant de cet ordinateur peut alors lire et modifier les cartons d'orgue ouverts, par MCP.", nl: "Een assistent op deze computer kan dan de open boeken lezen en wijzigen, via MCP.", de: "Ein Assistent auf diesem Computer kann dann die offenen Bücher über MCP lesen und ändern." }
    preferences_mcp_enable: { en: "Start the MCP server with the studio", fr: "Démarrer le serveur MCP avec le studio", nl: "MCP-server samen met de studio starten", de: "MCP-Server mit dem Studio starten" }
    preferences_mcp_address: { en: "Address to give the assistant: {url}", fr: "Adresse à donner à l'assistant : {url}", nl: "Adres voor de assistent: {url}", de: "Adresse für den Assistenten: {url}" }
    preferences_mcp_running: { en: "The server is running.", fr: "Le serveur est en marche.", nl: "De server draait.", de: "Der Server läuft." }
    mcp_not_started: { en: "The MCP server did not start: {err}", fr: "Le serveur MCP n'a pas démarré : {err}", nl: "De MCP-server is niet gestart: {err}", de: "Der MCP-Server wurde nicht gestartet: {err}" }
    preferences_assistant_test: { en: "Test connection", fr: "Tester la connexion", nl: "Verbinding testen", de: "Verbindung testen" }
    preferences_assistant_test_ok: { en: "The provider answered.", fr: "Le fournisseur a répondu.", nl: "De aanbieder heeft geantwoord.", de: "Der Anbieter hat geantwortet." }
    preferences_provider_off: { en: "None", fr: "Aucun", nl: "Geen", de: "Keiner" }
    preferences_provider_openai: { en: "OpenAI", fr: "OpenAI", nl: "OpenAI", de: "OpenAI" }
    preferences_provider_anthropic: { en: "Anthropic", fr: "Anthropic", nl: "Anthropic", de: "Anthropic" }
    preferences_provider_gemini: { en: "Google Gemini", fr: "Google Gemini", nl: "Google Gemini", de: "Google Gemini" }
    preferences_provider_mistral: { en: "Mistral", fr: "Mistral", nl: "Mistral", de: "Mistral" }
    preferences_provider_ollama: { en: "Ollama", fr: "Ollama", nl: "Ollama", de: "Ollama" }
    preferences_provider_compat: { en: "OpenAI-compatible", fr: "Compatible OpenAI", nl: "OpenAI-compatibel", de: "OpenAI-kompatibel" }
    preferences_provider_cursor: { en: "Cursor", fr: "Cursor", nl: "Cursor", de: "Cursor" }
    preferences_assistant_cursor_hint: { en: "Paste the Cursor API key. The default URL is the OpenAI-compatible Grok endpoint. Leave the model as grok-4.7 unless you want another Grok model.", fr: "Collez la clé API Cursor. L'URL par défaut est le point d'accès Grok compatible OpenAI. Laissez le modèle grok-4.7, sauf pour un autre modèle Grok.", nl: "Plak de Cursor-API-sleutel. De standaard-URL is het OpenAI-compatibele Grok-eindpunt. Laat het model grok-4.7, tenzij u een ander Grok-model wilt.", de: "Fügen Sie den Cursor-API-Schlüssel ein. Die Standard-URL ist der OpenAI-kompatible Grok-Endpunkt. Lassen Sie das Modell grok-4.7, außer Sie wollen ein anderes Grok-Modell." }
    assistant_title: { en: "Assistant", fr: "Assistant", nl: "Assistent", de: "Assistent" }
    assistant_hint: { en: "Ask about the open book. The assistant can run the same commands as the menus.", fr: "Posez une question sur le carton d'orgue ouvert. L'assistant peut lancer les mêmes commandes que les menus.", nl: "Stel een vraag over het open boek. De assistent kan dezelfde opdrachten uitvoeren als de menu's.", de: "Fragen Sie zum offenen Buch. Der Assistent kann dieselben Befehle ausführen wie die Menüs." }
    assistant_empty: { en: "Ask about the book, the scale, or a check.", fr: "Posez une question sur le carton d'orgue, la gamme ou un contrôle.", nl: "Vraag naar het boek, de schaal of een controle.", de: "Fragen Sie zum Buch, zur Skala oder zu einer Prüfung." }
    assistant_disabled: { en: "Turn the assistant on in Preferences.", fr: "Activez l'assistant dans les Préférences.", nl: "Zet de assistent aan in Voorkeuren.", de: "Schalten Sie den Assistenten in den Einstellungen ein." }
    assistant_open_preferences: { en: "Open Preferences", fr: "Ouvrir les Préférences", nl: "Voorkeuren openen", de: "Einstellungen öffnen" }
    assistant_placeholder: { en: "Ask the assistant", fr: "Demander à l'assistant", nl: "Vraag de assistent", de: "Assistenten fragen" }
    assistant_selection_time: { en: "The assistant sees your selection: {from} to {to}, {n} holes.", fr: "L'assistant voit votre sélection : de {from} à {to}, {n} trous.", nl: "De assistent ziet je selectie: {from} tot {to}, {n} gaten.", de: "Der Assistent sieht Ihre Auswahl: {from} bis {to}, {n} Löcher." }
    assistant_selection_tracks: { en: "The assistant sees your selection: tracks {tracks}, {n} holes.", fr: "L'assistant voit votre sélection : pistes {tracks}, {n} trous.", nl: "De assistent ziet je selectie: sporen {tracks}, {n} gaten.", de: "Der Assistent sieht Ihre Auswahl: Spuren {tracks}, {n} Löcher." }
    assistant_selection_both: { en: "The assistant sees your selection: {from} to {to}, tracks {tracks}, {n} holes.", fr: "L'assistant voit votre sélection : de {from} à {to}, pistes {tracks}, {n} trous.", nl: "De assistent ziet je selectie: {from} tot {to}, sporen {tracks}, {n} gaten.", de: "Der Assistent sieht Ihre Auswahl: {from} bis {to}, Spuren {tracks}, {n} Löcher." }
    assistant_send: { en: "Send", fr: "Envoyer", nl: "Versturen", de: "Senden" }
    assistant_stop: { en: "Stop", fr: "Arrêter", nl: "Stoppen", de: "Stopp" }
    assistant_you: { en: "You", fr: "Vous", nl: "U", de: "Sie" }
    assistant_reply: { en: "Assistant", fr: "Assistant", nl: "Assistent", de: "Assistent" }
    assistant_open_window: { en: "Open in window", fr: "Ouvrir en fenêtre", nl: "In venster openen", de: "Im Fenster öffnen" }
    assistant_dock: { en: "Dock at bottom", fr: "Ancrer en bas", nl: "Onderaan vastzetten", de: "Unten andocken" }
    assistant_close: { en: "Close", fr: "Fermer", nl: "Sluiten", de: "Schließen" }
    assistant_too_many_steps: { en: "The assistant ran too many actions without answering. Try again, or open the book from the File menu.", fr: "L'assistant a enchaîné trop d'actions sans répondre. Réessayez, ou ouvrez le carton d'orgue depuis le menu Fichier.", nl: "De assistent heeft te veel acties uitgevoerd zonder te antwoorden. Probeer opnieuw, of open het boek via het menu Bestand.", de: "Der Assistent hat zu viele Aktionen ausgeführt, ohne zu antworten. Versuchen Sie es erneut, oder öffnen Sie das Buch über das Menü Datei." }
    assistant_sending: { en: "Sending your question…", fr: "Envoi de la question…", nl: "Vraag wordt verstuurd…", de: "Frage wird gesendet…" }
    assistant_reading: { en: "Reading the studio…", fr: "Lecture du studio…", nl: "Studio wordt gelezen…", de: "Studio wird gelesen…" }
    assistant_reading_desk: { en: "Reading the desk…", fr: "Lecture du bureau…", nl: "Werkblad wordt gelezen…", de: "Arbeitsfläche wird gelesen…" }
    assistant_reading_book: { en: "Reading the book…", fr: "Lecture du carton d'orgue…", nl: "Boek wordt gelezen…", de: "Buch wird gelesen…" }
    assistant_reading_library: { en: "Reading the library…", fr: "Lecture de la bibliothèque…", nl: "Bibliotheek wordt gelezen…", de: "Bibliothek wird gelesen…" }
    assistant_reading_instrument: { en: "Reading the instrument…", fr: "Lecture de l'instrument…", nl: "Instrument wordt gelezen…", de: "Instrument wird gelesen…" }
    assistant_creating: { en: "Starting the provider…", fr: "Démarrage du fournisseur…", nl: "Aanbieder wordt gestart…", de: "Anbieter wird gestartet…" }
    assistant_thinking: { en: "The assistant is thinking…", fr: "L'assistant réfléchit…", nl: "De assistent denkt na…", de: "Der Assistent denkt nach…" }
    assistant_writing: { en: "The assistant is writing…", fr: "L'assistant rédige…", nl: "De assistent schrijft…", de: "Der Assistent schreibt…" }
    assistant_waiting: { en: "Still waiting for a reply. This can take a while…", fr: "Toujours en attente d'une réponse. Cela peut prendre un moment…", nl: "Nog wachten op een antwoord. Dit kan even duren…", de: "Noch keine Antwort. Das kann eine Weile dauern…" }
    assistant_done_nothing: { en: "Book unchanged", fr: "Carton d'orgue inchangé", nl: "Boek ongewijzigd", de: "Buch unverändert" }
    assistant_done_edited: { en: "Book changed: {before} → {after} holes", fr: "Carton d'orgue modifié : {before} → {after} trous", nl: "Boek gewijzigd: {before} → {after} gaten", de: "Buch geändert: {before} → {after} Löcher" }
    assistant_done_opened: { en: "Book opened: {name}", fr: "Carton d'orgue ouvert : {name}", nl: "Boek geopend: {name}", de: "Buch geöffnet: {name}" }
    assistant_done_made: { en: "Book created: {name}, {n} holes", fr: "Carton d'orgue créé : {name}, {n} trous", nl: "Boek gemaakt: {name}, {n} gaten", de: "Buch erstellt: {name}, {n} Löcher" }
    assistant_done_written: { en: "File written: {path}", fr: "Fichier écrit : {path}", nl: "Bestand geschreven: {path}", de: "Datei geschrieben: {path}" }
    assistant_waiting_run: { en: "Waiting for the previous reply to finish…", fr: "Attente de la fin de la réponse précédente…", nl: "Wachten tot het vorige antwoord klaar is…", de: "Warten, bis die vorige Antwort fertig ist…" }
    assistant_working: { en: "The assistant is acting on the studio…", fr: "L'assistant agit sur le studio…", nl: "De assistent werkt in de studio…", de: "Der Assistent arbeitet im Studio…" }
    assistant_commanding: { en: "Running a studio command…", fr: "L'assistant lance une commande…", nl: "Studio-opdracht wordt uitgevoerd…", de: "Studio-Befehl wird ausgeführt…" }
    assistant_viewing: { en: "Showing the studio…", fr: "Affichage du studio…", nl: "Studio wordt getoond…", de: "Studio wird angezeigt…" }
    assistant_stopping: { en: "Stopping…", fr: "Arrêt en cours…", nl: "Stoppen…", de: "Wird gestoppt…" }
    assistant_elapsed: { en: "{phase} {seconds} s", fr: "{phase} {seconds} s", nl: "{phase} {seconds} s", de: "{phase} {seconds} s" }
    assistant_busy_placeholder: { en: "Wait for the reply, or press Stop.", fr: "Attendez la réponse, ou appuyez sur Arrêter.", nl: "Wacht op het antwoord, of druk op Stoppen.", de: "Warten Sie auf die Antwort, oder drücken Sie Stopp." }
    assistant_send_busy: { en: "Wait for the reply, or press Stop.", fr: "Attendez la réponse, ou appuyez sur Arrêter.", nl: "Wacht op het antwoord, of druk op Stoppen.", de: "Warten Sie auf die Antwort, oder drücken Sie Stopp." }
    assistant_stop_hover: { en: "Interrupts the current reply.", fr: "Interrompt la réponse en cours.", nl: "Onderbreekt het huidige antwoord.", de: "Unterbricht die aktuelle Antwort." }
    assistant_stopped: { en: "The reply was stopped.", fr: "La réponse a été interrompue.", nl: "Het antwoord is gestopt.", de: "Die Antwort wurde gestoppt." }
    assistant_empty_reply: { en: "The provider sent an empty reply. Try again.", fr: "Le fournisseur a renvoyé une réponse vide. Réessayez.", nl: "De aanbieder stuurde een leeg antwoord. Probeer opnieuw.", de: "Der Anbieter hat eine leere Antwort gesendet. Versuchen Sie es erneut." }
    assistant_agent_busy: { en: "The previous reply is still running. Wait for it to finish, then send again.", fr: "La réponse précédente est encore en cours. Attendez la fin, puis renvoyez.", nl: "Het vorige antwoord loopt nog. Wacht tot het klaar is en verstuur opnieuw.", de: "Die vorige Antwort läuft noch. Warten Sie, bis sie fertig ist, und senden Sie erneut." }
    assistant_timed_out: { en: "The provider took too long. Try again.", fr: "Le fournisseur a mis trop de temps. Réessayez.", nl: "De aanbieder deed er te lang over. Probeer opnieuw.", de: "Der Anbieter hat zu lange gebraucht. Versuchen Sie es erneut." }
    assistant_dictate: { en: "Dictate", fr: "Dictée", nl: "Dicteren", de: "Diktieren" }
    assistant_dictate_stop: { en: "Stop dictation", fr: "Arrêter la dictée", nl: "Dictatie stoppen", de: "Diktat stoppen" }
    assistant_dictate_hover: { en: "Speak, then stop. The text goes into the question.", fr: "Parlez, puis arrêtez. Le texte va dans la question.", nl: "Spreek, stop daarna. De tekst komt in de vraag.", de: "Sprechen Sie, dann stoppen. Der Text kommt in die Frage." }
    assistant_dictate_unavailable: { en: "Dictation is not available with this provider.", fr: "La dictée n'est pas disponible chez ce fournisseur.", nl: "Dicteren is niet beschikbaar bij deze aanbieder.", de: "Diktat ist bei diesem Anbieter nicht verfügbar." }
    assistant_listening: { en: "Listening…", fr: "Écoute…", nl: "Luisteren…", de: "Hören…" }
    assistant_transcribing: { en: "Transcribing…", fr: "Transcription…", nl: "Transcriberen…", de: "Transkribieren…" }
    assistant_speech_unsupported: { en: "This provider has no speech-to-text API. Choose OpenAI, Mistral, Gemini, Ollama, or an OpenAI-compatible URL.", fr: "Ce fournisseur n'a pas d'API de dictée. Choisissez OpenAI, Mistral, Gemini, Ollama, ou une URL compatible OpenAI.", nl: "Deze aanbieder heeft geen spraak-naar-tekst-API. Kies OpenAI, Mistral, Gemini, Ollama of een OpenAI-compatibele URL.", de: "Dieser Anbieter hat keine Sprache-zu-Text-API. Wählen Sie OpenAI, Mistral, Gemini, Ollama oder eine OpenAI-kompatible URL." }
    assistant_speech_empty: { en: "Nothing was heard. Try again, closer to the microphone.", fr: "Rien n'a été entendu. Réessayez, plus près du microphone.", nl: "Er is niets gehoord. Probeer opnieuw, dichter bij de microfoon.", de: "Es wurde nichts gehört. Versuchen Sie es erneut, näher am Mikrofon." }
    assistant_mic_missing: { en: "No microphone is available.", fr: "Aucun microphone n'est disponible.", nl: "Er is geen microfoon beschikbaar.", de: "Es ist kein Mikrofon verfügbar." }
    assistant_mic_denied: { en: "The microphone could not be opened. Check the system permission.", fr: "Le microphone n'a pas pu être ouvert. Vérifiez l'autorisation système.", nl: "De microfoon kon niet worden geopend. Controleer de systeemmachtiging.", de: "Das Mikrofon konnte nicht geöffnet werden. Prüfen Sie die Systemberechtigung." }

    dialog_open_book: { en: "Open book", fr: "Ouvrir un carton d'orgue", nl: "Boek openen", de: "Buch öffnen" }
    dialog_save_2010: { en: "Save as 2010", fr: "Enregistrer au format 2010", nl: "Opslaan als 2010", de: "Als 2010 speichern" }
    dialog_save_as: { en: "Save as", fr: "Enregistrer sous", nl: "Opslaan als", de: "Speichern unter" }
    dialog_save_book: { en: "Save book", fr: "Enregistrer le carton d'orgue", nl: "Boek opslaan", de: "Buch speichern" }
    dialog_folder: { en: "Instrument folder", fr: "Dossier d'instruments", nl: "Instrumentmap", de: "Instrumentordner" }
    dialog_import_midi: { en: "Import MIDI", fr: "Importer un MIDI", nl: "MIDI importeren", de: "MIDI importieren" }
    file_window_open: { en: "The file window is already open.", fr: "La fenêtre de fichier est déjà ouverte.", nl: "Het bestandsvenster is al open.", de: "Das Dateifenster ist bereits geöffnet." }
    could_not_start_file_window: { en: "Could not open the file window: {err}", fr: "Impossible d'ouvrir la fenêtre de fichier : {err}", nl: "Kan het bestandsvenster niet openen: {err}", de: "Konnte das Dateifenster nicht öffnen: {err}" }
    filter_book: { en: "Book", fr: "Carton d'orgue", nl: "Boek", de: "Buch" }
    transpose_title: { en: "Transpose", fr: "Transposer", nl: "Transponeren", de: "Transponieren" }
    semitones: { en: "Semitones", fr: "Demi-tons", nl: "Halve tonen", de: "Halbtöne" }
    apply: { en: "Apply", fr: "Appliquer", nl: "Toepassen", de: "Anwenden" }
    cancel: { en: "Cancel", fr: "Annuler", nl: "Annuleren", de: "Abbrechen" }
    transposition_semitones: { en: "Transposition in semitones", fr: "Transposition en demi-tons", nl: "Transpositie in halve tonen", de: "Transposition in Halbtönen" }
    import: { en: "Import", fr: "Importer", nl: "Importeren", de: "Importieren" }
    export: { en: "Export", fr: "Exporter", nl: "Exporteren", de: "Exportieren" }
    midi_import_file: { en: "MIDI file", fr: "Fichier MIDI", nl: "MIDI-bestand", de: "MIDI-Datei" }
    midi_import_file_hint: { en: "Choose a MIDI or KAR file. The notes are read before a book is made.", fr: "Choisissez un fichier MIDI ou KAR. Les notes sont lues avant de créer le carton d'orgue.", nl: "Kies een MIDI- of KAR-bestand. De noten worden gelezen voordat een boek wordt gemaakt.", de: "Wählen Sie eine MIDI- oder KAR-Datei. Die Noten werden gelesen, bevor ein Buch entsteht." }
    midi_choose_file: { en: "Choose MIDI file…", fr: "Choisir un fichier MIDI…", nl: "MIDI-bestand kiezen…", de: "MIDI-Datei wählen…" }
    midi_import_file_line: { en: "{name} · {notes} notes · {from} to {to} · {duration}", fr: "{name} · {notes} notes · {from} à {to} · {duration}", nl: "{name} · {notes} noten · {from} tot {to} · {duration}", de: "{name} · {notes} Noten · {from} bis {to} · {duration}" }
    midi_import_no_notes: { en: "This file has no notes.", fr: "Ce fichier n'a aucune note.", nl: "Dit bestand heeft geen noten.", de: "Diese Datei hat keine Noten." }
    midi_import_instrument_hint: { en: "The new book copies this instrument's scale.", fr: "Le nouveau carton d'orgue copie la gamme de cet instrument.", nl: "Het nieuwe boek kopieert de schaal van dit instrument.", de: "Das neue Buch kopiert die Skala dieses Instruments." }
    midi_import_scale_fallback: { en: "Using the scale {name}.", fr: "Gamme utilisée : {name}.", nl: "Gebruikte schaal: {name}.", de: "Verwendete Skala: {name}." }
    midi_import_fit: { en: "Fit on the scale", fr: "Tenue sur la gamme", nl: "Passing op de schaal", de: "Passung auf die Skala" }
    midi_import_fit_hint: { en: "The grid and the roll show which notes find a track.", fr: "La grille et le rouleau montrent quelles notes trouvent une piste.", nl: "Het raster en de rol tonen welke noten een spoor vinden.", de: "Raster und Rolle zeigen, welche Noten eine Spur finden." }
    midi_import_fit_line: { en: "{matched} notes on a track · {unmatched} with no track", fr: "{matched} notes sur une piste · {unmatched} sans piste", nl: "{matched} noten op een spoor · {unmatched} zonder spoor", de: "{matched} Noten auf einer Spur · {unmatched} ohne Spur" }
    midi_import_bass_line: { en: "{bass} bass notes on the bass stop · {total} bass notes", fr: "{bass} basses sur le jeu de basse · {total} notes de basse", nl: "{bass} basnoten op het basregister · {total} basnoten", de: "{bass} Basstöne auf dem Bassregister · {total} Basstöne" }
    midi_import_holes_line: { en: "{holes} holes after doubling.", fr: "{holes} trous après doublement.", nl: "{holes} gaten na verdubbeling.", de: "{holes} Löcher nach der Verdopplung." }
    midi_import_miss_list: { en: "Notes with no track", fr: "Notes sans piste", nl: "Noten zonder spoor", de: "Noten ohne Spur" }
    midi_import_file_demand: { en: "File", fr: "Fichier", nl: "Bestand", de: "Datei" }
    midi_import_channels: { en: "{count} channels", fr: "{count} canaux", nl: "{count} kanalen", de: "{count} Kanäle" }
    midi_import_key_signature: { en: "key {alter} {mode}", fr: "armure {alter} {mode}", nl: "toonsoort {alter} {mode}", de: "Tonart {alter} {mode}" }
    midi_import_major: { en: "major", fr: "majeur", nl: "majeur", de: "Dur" }
    midi_import_minor: { en: "minor", fr: "mineur", nl: "mineur", de: "Moll" }
    midi_import_all_matched: { en: "Every note finds a track.", fr: "Chaque note trouve une piste.", nl: "Elke noot vindt een spoor.", de: "Jede Note findet eine Spur." }
    midi_import_need_file: { en: "Choose a MIDI file to see the notes.", fr: "Choisissez un fichier MIDI pour voir les notes.", nl: "Kies een MIDI-bestand om de noten te zien.", de: "Wählen Sie eine MIDI-Datei, um die Noten zu sehen." }
    midi_import_need_scale: { en: "Choose an instrument to see which notes fit.", fr: "Choisissez un instrument pour voir quelles notes tiennent.", nl: "Kies een instrument om te zien welke noten passen.", de: "Wählen Sie ein Instrument, um zu sehen, welche Noten passen." }
    midi_import_unmatched_pitch: { en: "{note} · channel {channel} · {count} notes · {reason}", fr: "{note} · canal {channel} · {count} notes · {reason}", nl: "{note} · kanaal {channel} · {count} noten · {reason}", de: "{note} · Kanal {channel} · {count} Noten · {reason}" }
    midi_miss_outside: { en: "outside MIDI", fr: "hors MIDI", nl: "buiten MIDI", de: "außerhalb von MIDI" }
    midi_miss_percussion: { en: "no percussion track", fr: "aucune piste de percussion", nl: "geen slagwerkspoor", de: "keine Schlagzeugspur" }
    midi_miss_range: { en: "outside the instrument range", fr: "hors de l'étendue de l'instrument", nl: "buiten het bereik van het instrument", de: "außerhalb des Instrumentumfangs" }
    midi_miss_scale: { en: "not on the scale", fr: "absente de la gamme", nl: "niet op de schaal", de: "nicht auf der Skala" }
    midi_import_transpose: { en: "Transposition", fr: "Transposition", nl: "Transpositie", de: "Transposition" }
    midi_import_transpose_hint: { en: "A shift is added to every note. Octave folding moves a missing pitch to another octave.", fr: "Un décalage s'ajoute à chaque note. Le repli d'octave place une hauteur absente dans une autre octave.", nl: "Een verschuiving wordt bij elke noot opgeteld. Octaafvouwen zet een ontbrekende toon in een ander octaaf.", de: "Jede Note wird verschoben. Oktavfaltung legt eine fehlende Tonhöhe in eine andere Oktave." }
    midi_fold_octaves: { en: "Fold missing notes by octaves", fr: "Replier les notes absentes par octaves", nl: "Ontbrekende noten per octaaf vouwen", de: "Fehlende Noten oktavweise falten" }
    midi_import_best: { en: "Best fit: {semitones} semitones, {matched} notes on a track.", fr: "Meilleure tenue : {semitones} demi-tons, {matched} notes sur une piste.", nl: "Beste passing: {semitones} halve tonen, {matched} noten op een spoor.", de: "Beste Passung: {semitones} Halbtöne, {matched} Noten auf einer Spur." }
    midi_import_use_best: { en: "Use this transposition", fr: "Utiliser cette transposition", nl: "Deze transpositie gebruiken", de: "Diese Transposition verwenden" }
    midi_import_fold_gain: { en: "Octave folding would place {count} more notes.", fr: "Le repli d'octave placerait {count} notes de plus.", nl: "Octaafvouwen zou {count} noten meer plaatsen.", de: "Oktavfaltung würde {count} weitere Noten setzen." }
    midi_import_apply_fold: { en: "Fold by octaves", fr: "Replier par octaves", nl: "Per octaaf vouwen", de: "Oktavweise falten" }
    midi_import_shift_strip: { en: "Each choice is a shift in semitones, the notes that find a track, then the bass notes on the bass stop.", fr: "Chaque choix est un décalage en demi-tons, les notes qui trouvent une piste, puis les basses sur le jeu de basse.", nl: "Elke keuze is een verschuiving in halve tonen, de noten die een spoor vinden, daarna de basnoten op het basregister.", de: "Jede Wahl ist eine Verschiebung in Halbtönen, die Noten, die eine Spur finden, danach die Basstöne auf dem Bassregister." }
    midi_import_semitone_unit: { en: " semitones", fr: " demi-tons", nl: " halve tonen", de: " Halbtöne" }
    midi_import_best_bass: { en: "Keep basses: {semitones} semitones, {bass} bass notes, {matched} notes on a track.", fr: "Garder les basses : {semitones} demi-tons, {bass} basses, {matched} notes sur une piste.", nl: "Bas behouden: {semitones} halve tonen, {bass} basnoten, {matched} noten op een spoor.", de: "Bass behalten: {semitones} Halbtöne, {bass} Basstöne, {matched} Noten auf einer Spur." }
    midi_import_use_bass: { en: "Use this bass transposition", fr: "Utiliser cette transposition de basse", nl: "Deze bastranspositie gebruiken", de: "Diese Basstransposition verwenden" }
    midi_import_double: { en: "Doubling", fr: "Doublement", nl: "Verdubbeling", de: "Verdopplung" }
    midi_import_double_hint: { en: "A doubled note is punched again on another stop that has the same pitch.", fr: "Une note doublée est aussi perforée sur un autre jeu qui a la même hauteur.", nl: "Een verdubbelde noot wordt ook geponst op een ander register met dezelfde toonhoogte.", de: "Eine verdoppelte Note wird auch auf einem anderen Register mit derselben Tonhöhe gestanzt." }
    midi_import_double_group: { en: "Also punch {group} ({count} shared pitches)", fr: "Percer aussi {group} ({count} hauteurs communes)", nl: "Ook {group} ponsen ({count} gedeelde toonhoogten)", de: "Auch {group} stanzen ({count} gemeinsame Tonhöhen)" }
    midi_import_no_double: { en: "This scale has no pitch shared by two stops.", fr: "Cette gamme n'a aucune hauteur commune à deux jeux.", nl: "Deze schaal heeft geen toonhoogte die twee registers delen.", de: "Diese Skala hat keine Tonhöhe, die zwei Register teilen." }
    midi_import_open_model: { en: "Adjust in the model editor…", fr: "Ajuster dans l'éditeur de modèle…", nl: "Aanpassen in de modelbewerker…", de: "Im Modelleditor anpassen…" }
    midi_import_choose_scale: { en: "Choose an instrument.", fr: "Choisissez un instrument.", nl: "Kies een instrument.", de: "Wählen Sie ein Instrument." }
    midi_import_model_opened: { en: "Opened the import graph in the model editor.", fr: "Graphe d'import ouvert dans l'éditeur de modèle.", nl: "Importgrafiek geopend in de modelbewerker.", de: "Importgraph im Modelleditor geöffnet." }
    midi_import_need_path: { en: "The model editor needs the MIDI file path.", fr: "L'éditeur de modèle a besoin du chemin du fichier MIDI.", nl: "De modelbewerker heeft het pad van het MIDI-bestand nodig.", de: "Der Modelleditor braucht den Pfad der MIDI-Datei." }

    welcome_native: { en: "Create a new book from the File menu, or open a book or an instrument folder.", fr: "Créez un nouveau carton d'orgue par le menu Fichier, ou ouvrez un carton d'orgue ou un dossier d'instruments.", nl: "Maak een nieuw boek via het menu Bestand, of open een boek of een instrumentmap.", de: "Legen Sie ein neues Buch über das Menü Datei an, oder öffnen Sie ein Buch oder einen Instrumentordner." }
    new_book_title: { en: "New book", fr: "Nouveau carton d'orgue", nl: "Nieuw boek", de: "Neues Buch" }
    new_book_instrument_hint: { en: "Choose the instrument. The drawing is the carton seen across its width: each band is a track.", fr: "Choisissez l'instrument. Le dessin est le carton vu en travers : chaque bande est une piste.", nl: "Kies het instrument. De tekening is het boek over de breedte: elke band is een spoor.", de: "Wählen Sie das Instrument. Die Zeichnung ist das Buch über die Breite: jedes Band ist eine Spur." }
    new_book_pick: { en: "Choose an instrument.", fr: "Choisissez un instrument.", nl: "Kies een instrument.", de: "Wählen Sie ein Instrument." }
    new_book_book: { en: "Book", fr: "Carton d'orgue", nl: "Boek", de: "Buch" }
    new_book_book_hint: { en: "These fields are stored with the book.", fr: "Ces champs sont enregistrés avec le carton d'orgue.", nl: "Deze velden worden bij het boek bewaard.", de: "Diese Felder werden mit dem Buch gespeichert." }
    field_title: { en: "Title", fr: "Titre", nl: "Titel", de: "Titel" }
    field_author: { en: "Author", fr: "Auteur", nl: "Auteur", de: "Autor" }
    field_arranger: { en: "Arranger", fr: "Arrangeur", nl: "Arrangeur", de: "Arrangeur" }
    field_genre: { en: "Genre", fr: "Genre", nl: "Genre", de: "Genre" }
    new_book_construct_hint: { en: "The new book copies this definition. The instrument file stays as it is.", fr: "Le nouveau carton d'orgue copie cette définition. Le fichier d'instrument reste inchangé.", nl: "Het nieuwe boek kopieert deze definitie. Het instrumentbestand blijft zoals het is.", de: "Das neue Buch kopiert diese Definition. Die Instrumentdatei bleibt unverändert." }
    choose_instrument: { en: "Choose", fr: "Choisir", nl: "Kiezen", de: "Wählen" }
    instrument_definition: { en: "Definition", fr: "Définition", nl: "Definitie", de: "Definition" }
    instrument_definition_hint: { en: "These facts come from the scale. Change them in the scale editor.", fr: "Ces faits viennent de la gamme. Modifiez-les dans l'éditeur de gamme.", nl: "Deze gegevens komen uit de schaal. Wijzig ze in de schaalbewerker.", de: "Diese Angaben kommen aus der Skala. Ändern Sie sie im Skalen-Editor." }
    instrument_format: { en: "{width} mm · {tracks} tracks · {speed} mm/s", fr: "{width} mm · {tracks} pistes · {speed} mm/s", nl: "{width} mm · {tracks} sporen · {speed} mm/s", de: "{width} mm · {tracks} Spuren · {speed} mm/s" }
    instrument_paper: { en: "Width {width} mm · first track {axis} mm · between tracks {gap} mm · perforation {hole} mm", fr: "Largeur {width} mm · première piste {axis} mm · entre les pistes {gap} mm · perforation {hole} mm", nl: "Breedte {width} mm · eerste spoor {axis} mm · tussen sporen {gap} mm · perforatie {hole} mm", de: "Breite {width} mm · erste Spur {axis} mm · zwischen Spuren {gap} mm · Perforation {hole} mm" }
    instrument_speed_line: { en: "Speed {speed} mm/s", fr: "Vitesse {speed} mm/s", nl: "Snelheid {speed} mm/s", de: "Geschwindigkeit {speed} mm/s" }
    instrument_tracks_line: { en: "{notes} notes · {percussion} percussion · {registers} registers · {silent} empty", fr: "{notes} notes · {percussion} percussions · {registers} registres · {silent} vides", nl: "{notes} noten · {percussion} slagwerk · {registers} registers · {silent} leeg", de: "{notes} Noten · {percussion} Schlagzeug · {registers} Register · {silent} leer" }
    instrument_no_notes: { en: "No note tracks.", fr: "Aucune piste de note.", nl: "Geen nootsporen.", de: "Keine Notenspuren." }
    instrument_groups_line: { en: "Pipe stops: {names}", fr: "Jeux : {names}", nl: "Registers: {names}", de: "Register: {names}" }
    instrument_no_groups: { en: "No pipe-stop groups.", fr: "Aucun groupe de jeux.", nl: "Geen registergroepen.", de: "Keine Registergruppen." }
    instrument_limits: { en: "Minimum hole {hole} mm · minimum gap {gap} mm", fr: "Trou minimal {hole} mm · intervalle minimal {gap} mm", nl: "Minimaal gat {hole} mm · minimale tussenruimte {gap} mm", de: "Minimales Loch {hole} mm · minimale Lücke {gap} mm" }
    instrument_limit_hole: { en: "Minimum hole {hole} mm", fr: "Trou minimal {hole} mm", nl: "Minimaal gat {hole} mm", de: "Minimales Loch {hole} mm" }
    instrument_limit_gap: { en: "Minimum gap {gap} mm", fr: "Intervalle minimal {gap} mm", nl: "Minimale tussenruimte {gap} mm", de: "Minimale Lücke {gap} mm" }
    instrument_no_limits: { en: "No hole limits on this scale.", fr: "Aucun contrôle de trou sur cette gamme.", nl: "Geen gatlimieten op deze schaal.", de: "Keine Lochgrenzen auf dieser Skala." }
    instrument_scale_name: { en: "Scale {name}", fr: "Gamme {name}", nl: "Schaal {name}", de: "Skala {name}" }
    instrument_paper_width: { en: "{width} mm", fr: "{width} mm", nl: "{width} mm", de: "{width} mm" }
    instrument_paper_hover: { en: "Cross-section of the carton. Each band is a track. Track 0 is the marked edge. A wider drawing is a wider carton.", fr: "Coupe du carton, en travers. Chaque bande est une piste. La piste 0 est le bord marqué. Un dessin plus large est un carton plus large.", nl: "Doorsnede van het boek. Elke band is een spoor. Spoor 0 is de gemarkeerde rand. Een bredere tekening is een breder boek.", de: "Querschnitt des Buchs. Jedes Band ist eine Spur. Spur 0 ist die markierte Kante. Eine breitere Zeichnung ist ein breiteres Buch." }
    instrument_track0: { en: "Track 0", fr: "Piste 0", nl: "Spoor 0", de: "Spur 0" }
    instrument_notes_heading: { en: "Notes", fr: "Notes", nl: "Noten", de: "Noten" }
    instrument_notes_hint: { en: "Each bar is one pipe-stop group, from the lowest note to the highest.", fr: "Chaque barre est un jeu, de la note la plus grave à la plus aiguë.", nl: "Elke balk is een registergroep, van de laagste tot de hoogste noot.", de: "Jeder Balken ist eine Registergruppe, von der tiefsten bis zur höchsten Note." }
    instrument_jeux_heading: { en: "Pipe stops", fr: "Jeux", nl: "Registers", de: "Register" }
    instrument_jeux_hint: { en: "A marked stop can be switched by the book. The others stay on.", fr: "Un jeu marqué peut être changé par le carton. Les autres restent en place.", nl: "Een gemarkeerd register kan door het boek worden geschakeld. De andere blijven aan.", de: "Ein markiertes Register kann vom Buch geschaltet werden. Die anderen bleiben an." }
    instrument_stop_carton: { en: "{name} · book", fr: "{name} · carton", nl: "{name} · boek", de: "{name} · Buch" }
    instrument_jeu_no_stops: { en: "Named group, no stops listed.", fr: "Jeu nommé, sans tuyaux listés.", nl: "Genoemde groep, geen registers vermeld.", de: "Benannte Gruppe, keine Register genannt." }
    instrument_jeu_range: { en: "{from}–{to} · {notes}", fr: "{from}–{to} · {notes}", nl: "{from}–{to} · {notes}", de: "{from}–{to} · {notes}" }
    instrument_no_register_tracks: { en: "The book has no track that changes the pipe stops.", fr: "Le carton n'a pas de piste pour changer les jeux.", nl: "Het boek heeft geen spoor dat de registers wijzigt.", de: "Das Buch hat keine Spur, die die Register ändert." }
    instrument_register_commands: { en: "Book commands: {names}", fr: "Ordres du carton : {names}", nl: "Boekcommando's: {names}", de: "Buchbefehle: {names}" }
    instrument_register_on: { en: "{group} · {stop}", fr: "{group} · {stop}", nl: "{group} · {stop}", de: "{group} · {stop}" }
    instrument_register_off: { en: "reset {group}", fr: "arrêt {group}", nl: "reset {group}", de: "Reset {group}" }
    instrument_register_all: { en: "all pipe stops", fr: "tous les jeux", nl: "alle registers", de: "alle Register" }
    instrument_percussion_heading: { en: "Percussion", fr: "Percussions", nl: "Slagwerk", de: "Schlagzeug" }
    instrument_percussion_hint: { en: "Each mark is one percussion note. The number is how many tracks play it.", fr: "Chaque marque est une note de percussion. Le nombre dit combien de pistes la jouent.", nl: "Elk merkteken is één slagwerknoot. Het getal zegt hoeveel sporen die spelen.", de: "Jede Marke ist eine Schlagzeugnote. Die Zahl sagt, wie viele Spuren sie spielen." }
    instrument_perc_tracks: { en: "{count} tracks", fr: "{count} pistes", nl: "{count} sporen", de: "{count} Spuren" }
    instrument_perc_one: { en: "1 track", fr: "1 piste", nl: "1 spoor", de: "1 Spur" }
    instrument_no_percussion: { en: "No percussion tracks.", fr: "Aucune piste de percussion.", nl: "Geen slagwerksporen.", de: "Keine Schlagzeugspuren." }
    instrument_notes_hover: { en: "{name}: {from} to {to}, {notes} notes.", fr: "{name} : {from} à {to}, {notes} notes.", nl: "{name}: {from} tot {to}, {notes} noten.", de: "{name}: {from} bis {to}, {notes} Noten." }
    create_book: { en: "Create book", fr: "Créer le carton d'orgue", nl: "Boek maken", de: "Buch erstellen" }
    created_book: { en: "Created {name}.", fr: "Créé : {name}.", nl: "Gemaakt: {name}.", de: "Angelegt: {name}." }
    welcome_web: { en: "Open a book from the File menu, or drop a .book file.", fr: "Ouvrez un carton d'orgue par le menu Fichier, ou déposez un fichier .book.", nl: "Open een boek via het menu Bestand, of zet een .book-bestand neer.", de: "Öffnen Sie ein Buch über das Menü Datei, oder legen Sie eine .book-Datei ab." }
    loading_instruments: { en: "Loading the shipped instruments.", fr: "Chargement des instruments fournis.", nl: "De meegeleverde instrumenten worden geladen.", de: "Die mitgelieferten Instrumente werden geladen." }
    waiting_for_instrument: { en: "Waiting for {name}.", fr: "En attente de {name}.", nl: "Wachten op {name}.", de: "Warten auf {name}." }
    loaded_instruments: { en: "Loaded {instruments} instruments.", fr: "{instruments} instruments chargés.", nl: "{instruments} instrumenten geladen.", de: "{instruments} Instrumente geladen." }
    could_not_load_instruments: { en: "Could not load the shipped instruments: {err}", fr: "Impossible de charger les instruments fournis : {err}", nl: "Kan de meegeleverde instrumenten niet laden: {err}", de: "Die mitgelieferten Instrumente konnten nicht geladen werden: {err}" }
    open_book_first: { en: "Open a book first.", fr: "Ouvrez d'abord un carton d'orgue.", nl: "Open eerst een boek.", de: "Öffnen Sie zuerst ein Buch." }
    open_folder_first: { en: "Open an instrument folder first.", fr: "Ouvrez d'abord un dossier d'instruments.", nl: "Open eerst een instrumentmap.", de: "Öffnen Sie zuerst einen Instrumentordner." }
    open_folder_to_hear: { en: "Open an instrument folder to hear the book's instrument.", fr: "Ouvrez un dossier d'instruments pour entendre l'instrument du carton d'orgue.", nl: "Open een instrumentmap om het instrument van het boek te horen.", de: "Öffnen Sie einen Instrumentordner, um das Instrument des Buchs zu hören." }
    open_folder_to_save: { en: "Open an instrument folder to save a scale.", fr: "Ouvrez un dossier d'instruments pour enregistrer une gamme.", nl: "Open een instrumentmap om een schaal op te slaan.", de: "Öffnen Sie einen Instrumentordner, um eine Skala zu speichern." }
    folder_is_desktop: { en: "The instrument folder is part of the desktop studio.", fr: "Le dossier d'instruments fait partie du studio pour ordinateur.", nl: "De instrumentmap hoort bij de studio op de computer.", de: "Der Instrumentordner gehört zum Desktop-Studio." }
    choose_midi: { en: "Choose a MIDI file.", fr: "Choisissez un fichier MIDI.", nl: "Kies een MIDI-bestand.", de: "Wählen Sie eine MIDI-Datei." }
    open_book_or_scale: { en: "Open a book or a scale before importing MIDI.", fr: "Ouvrez un carton d'orgue ou une gamme avant d'importer un MIDI.", nl: "Open een boek of een schaal voordat u MIDI importeert.", de: "Öffnen Sie ein Buch oder eine Skala, bevor Sie MIDI importieren." }
    select_scale_or_instrument: { en: "Select a scale or an instrument.", fr: "Sélectionnez une gamme ou un instrument.", nl: "Selecteer een schaal of een instrument.", de: "Wählen Sie eine Skala oder ein Instrument." }
    select_instrument_or_scale: { en: "Select an instrument or a scale.", fr: "Sélectionnez un instrument ou une gamme.", nl: "Selecteer een instrument of een schaal.", de: "Wählen Sie ein Instrument oder eine Skala." }
    restored_scales: { en: "Restored shipped scales.", fr: "Gammes fournies restaurées.", nl: "Meegeleverde schalen hersteld.", de: "Mitgelieferte Skalen wiederhergestellt." }
    undid: { en: "Undid the last edit.", fr: "Dernière modification annulée.", nl: "Laatste bewerking ongedaan gemaakt.", de: "Letzte Bearbeitung rückgängig gemacht." }
    redid: { en: "Redid the edit.", fr: "Modification rétablie.", nl: "Bewerking opnieuw uitgevoerd.", de: "Bearbeitung wiederholt." }
    nothing_selected: { en: "Nothing selected.", fr: "Rien n'est sélectionné.", nl: "Niets geselecteerd.", de: "Nichts ausgewählt." }
    clipboard_empty: { en: "Clipboard is empty.", fr: "Le presse-papiers est vide.", nl: "Het klembord is leeg.", de: "Die Zwischenablage ist leer." }
    no_overlaps: { en: "No overlapping holes.", fr: "Aucun trou ne se chevauche.", nl: "Geen overlappende gaten.", de: "Keine überlappenden Löcher." }
    transpose_zero: { en: "Transpose by 0 leaves every hole on its track.", fr: "Transposer de 0 laisse chaque trou sur sa piste.", nl: "Transponeren met 0 laat elk gat op zijn spoor.", de: "Transponieren um 0 lässt jedes Loch auf seiner Spur." }
    stop_playback: { en: "Stop playback to play at a time.", fr: "Arrêtez la lecture pour jouer à un instant.", nl: "Stop het afspelen om op een tijdstip te spelen.", de: "Stoppen Sie die Wiedergabe, um ab einem Zeitpunkt abzuspielen." }
    drag_two_pixels: { en: "Drag at least two pixels.", fr: "Glissez d'au moins deux pixels.", nl: "Sleep minstens twee pixels.", de: "Ziehen Sie mindestens zwei Pixel." }
    drag_on_track: { en: "Drag on a track.", fr: "Glissez sur une piste.", nl: "Sleep op een spoor.", de: "Ziehen Sie auf einer Spur." }
    create_track: { en: "Track {index}, {definition}.", fr: "Piste {index}, {definition}.", nl: "Spoor {index}, {definition}.", de: "Spur {index}, {definition}." }
    create_measure: { en: "Track {index}, {definition}. {length} mm ({seconds} s), from {start}.", fr: "Piste {index}, {definition}. {length} mm ({seconds} s), depuis {start}.", nl: "Spoor {index}, {definition}. {length} mm ({seconds} s), vanaf {start}.", de: "Spur {index}, {definition}. {length} mm ({seconds} s), ab {start}." }
    create_defined: { en: "Track {index}, {definition}. Length {length} mm ({seconds} s), from {start}.", fr: "Piste {index}, {definition}. Longueur {length} mm ({seconds} s), depuis {start}.", nl: "Spoor {index}, {definition}. Lengte {length} mm ({seconds} s), vanaf {start}.", de: "Spur {index}, {definition}. Länge {length} mm ({seconds} s), ab {start}." }
    create_minimum: { en: "Track {index}, {definition}. {length} mm ({seconds} s), from {start}. Minimum hole length is {length} mm.", fr: "Piste {index}, {definition}. {length} mm ({seconds} s), depuis {start}. La longueur minimale d'un trou est {length} mm.", nl: "Spoor {index}, {definition}. {length} mm ({seconds} s), vanaf {start}. De minimale gatlengte is {length} mm.", de: "Spur {index}, {definition}. {length} mm ({seconds} s), ab {start}. Die minimale Lochlänge ist {length} mm." }
    create_cut: { en: "Track {index}, {definition}. Cut {length} mm ({seconds} s), from {start}.", fr: "Piste {index}, {definition}. Coupe {length} mm ({seconds} s), depuis {start}.", nl: "Spoor {index}, {definition}. Knip {length} mm ({seconds} s), vanaf {start}.", de: "Spur {index}, {definition}. Schneidet {length} mm ({seconds} s), ab {start}." }
    punch_hover: { en: "Track {index}, {definition}. Punch {length} mm.", fr: "Piste {index}, {definition}. Poinçon {length} mm.", nl: "Spoor {index}, {definition}. Pons {length} mm.", de: "Spur {index}, {definition}. Stanze {length} mm." }
    punch_width: { en: "Punch {length} mm.", fr: "Poinçon {length} mm.", nl: "Pons {length} mm.", de: "Stanze {length} mm." }
    punched_hole: { en: "Punched a hole.", fr: "Trou perforé.", nl: "Gat geponst.", de: "Loch gestanzt." }
    fulfilled_craft: { en: "Fulfilled the craft.", fr: "Carton rebouché.", nl: "Karton gedicht.", de: "Karton geschlossen." }
    nothing_to_close: { en: "Nothing to close.", fr: "Rien à reboucher.", nl: "Niets om te dichten.", de: "Nichts zu schließen." }
    opened_new_bundle: { en: "Opened a new bundle from the scale on screen.", fr: "Nouveau paquet ouvert à partir de la gamme à l'écran.", nl: "Nieuwe bundel geopend vanuit de schaal op het scherm.", de: "Neues Bündel aus der angezeigten Skala geöffnet." }
    opened_new_instrument: { en: "Opened a new instrument.", fr: "Nouvel instrument ouvert.", nl: "Nieuw instrument geopend.", de: "Neues Instrument geöffnet." }
    deleted_selection: { en: "Deleted the selection.", fr: "Sélection supprimée.", nl: "Selectie verwijderd.", de: "Auswahl gelöscht." }
    pasted_holes: { en: "Pasted holes.", fr: "Trous collés.", nl: "Gaten geplakt.", de: "Löcher eingefügt." }
    merged_overlaps: { en: "Merged overlapping holes.", fr: "Trous chevauchants fusionnés.", nl: "Overlappende gaten samengevoegd.", de: "Überlappende Löcher zusammengeführt." }
    moved_holes: { en: "Moved holes.", fr: "Trous déplacés.", nl: "Gaten verplaatst.", de: "Löcher verschoben." }
    cut_span: { en: "Cut the span.", fr: "Intervalle coupé.", nl: "Stuk weggeknipt.", de: "Spanne ausgeschnitten." }
    nothing_to_cut: { en: "Nothing to cut.", fr: "Rien à couper.", nl: "Niets om weg te knippen.", de: "Nichts auszuschneiden." }
    added_hole: { en: "Added a hole.", fr: "Trou ajouté.", nl: "Gat toegevoegd.", de: "Loch hinzugefügt." }
    no_hole_added: { en: "No hole was added.", fr: "Aucun trou n'a été ajouté.", nl: "Er is geen gat toegevoegd.", de: "Es wurde kein Loch hinzugefügt." }
    shifted_book: { en: "Shifted the book.", fr: "Carton d'orgue décalé.", nl: "Boek verschoven.", de: "Buch verschoben." }
    no_hole_moved: { en: "No hole moved.", fr: "Aucun trou n'a bougé.", nl: "Geen gat verplaatst.", de: "Kein Loch wurde verschoben." }
    scaled_times: { en: "Scaled hole times.", fr: "Durées des trous mises à l'échelle.", nl: "Tijden van de gaten geschaald.", de: "Lochzeiten skaliert." }
    times_unchanged: { en: "Times were unchanged.", fr: "Les durées n'ont pas changé.", nl: "De tijden zijn niet veranderd.", de: "Die Zeiten sind unverändert." }
    no_issues: { en: "No issues.", fr: "Aucun problème.", nl: "Geen problemen.", de: "Keine Hinweise." }
    extensions: { en: "Extensions", fr: "Extensions", nl: "Extensies", de: "Erweiterungen" }
    none_paren: { en: "(none)", fr: "(aucun)", nl: "(geen)", de: "(keine)" }
    instruments: { en: "Instruments", fr: "Instruments", nl: "Instrumenten", de: "Instrumente" }
    filter: { en: "Filter", fr: "Filtre", nl: "Filter", de: "Filter" }
    no_instruments: { en: "No instruments.", fr: "Aucun instrument.", nl: "Geen instrumenten.", de: "Keine Instrumente." }
    edit_instrument: { en: "Edit instrument…", fr: "Modifier l'instrument…", nl: "Instrument bewerken…", de: "Instrument bearbeiten…" }
    scales: { en: "Scales", fr: "Gammes", nl: "Schalen", de: "Skalen" }
    no_scales: { en: "No scales.", fr: "Aucune gamme.", nl: "Geen schalen.", de: "Keine Skalen." }
    scripts_and_transforms: { en: "Scripts and transformations", fr: "Scripts et transformations", nl: "Scripts en transformaties", de: "Skripte und Transformationen" }
    none_in_repository: { en: "None in this repository.", fr: "Aucun dans ce dépôt.", nl: "Geen in deze verzameling.", de: "Keine in diesem Bestand." }
    show_book_scale: { en: "Show book scale", fr: "Afficher la gamme du carton d'orgue", nl: "Schaal van het boek tonen", de: "Skala des Buchs zeigen" }
    speed: { en: "Speed", fr: "Vitesse", nl: "Snelheid", de: "Geschwindigkeit" }
    save_scale: { en: "Save scale", fr: "Enregistrer la gamme", nl: "Schaal opslaan", de: "Skala speichern" }
    pipe_stops: { en: "Pipe stops", fr: "Jeux", nl: "Registers", de: "Register" }
    constraints: { en: "Constraints", fr: "Contrôles", nl: "Controles", de: "Prüfungen" }
    none_word: { en: "none", fr: "aucun", nl: "geen", de: "keine" }
    color_by_pitch_title: { en: "Color by pitch", fr: "Couleur par hauteur", nl: "Kleur per toonhoogte", de: "Farbe nach Tonhöhe" }
    colors_are_overlay: { en: "Colors are a display overlay and stay out of the file.", fr: "Les couleurs sont un affichage et ne sont pas écrites dans le fichier.", nl: "Kleuren zijn een weergave en komen niet in het bestand.", de: "Farben sind eine Anzeige und stehen nicht in der Datei." }
    issue_hole_short: { en: "Hole too short", fr: "Trou trop court", nl: "Gat te kort", de: "Loch zu kurz" }
    issue_gap_short: { en: "Gap too short", fr: "Intervalle trop court", nl: "Tussenruimte te kort", de: "Lücke zu kurz" }
    issue_overlap: { en: "Overlap", fr: "Chevauchement", nl: "Overlapping", de: "Überlappung" }
    kind_silent: { en: "silent", fr: "vide", nl: "leeg", de: "still" }
    kind_note_lower: { en: "note", fr: "note", nl: "noot", de: "Note" }
    kind_percussion_lower: { en: "percussion", fr: "percussion", nl: "slagwerk", de: "Schlagzeug" }
    kind_register_start: { en: "register start", fr: "registre ouvert", nl: "register aan", de: "Register an" }
    kind_register_reset: { en: "register reset", fr: "registre fermé", nl: "register uit", de: "Register aus" }
    column_track: { en: "tr", fr: "pst", nl: "sp", de: "sp" }
    column_kind: { en: "kind", fr: "type", nl: "soort", de: "Art" }
    column_midi: { en: "midi", fr: "midi", nl: "midi", de: "midi" }
    untitled: { en: "untitled", fr: "sans titre", nl: "naamloos", de: "unbenannt" }

    opened_book: { en: "Opened {name}.", fr: "Ouvert : {name}.", nl: "Geopend: {name}.", de: "Geöffnet: {name}." }
    help_opened: { en: "Opened the help page.", fr: "Page d'aide ouverte.", nl: "Helppagina geopend.", de: "Hilfeseite geöffnet." }
    help_open_failed: { en: "Could not open the help page: {err}", fr: "Impossible d'ouvrir la page d'aide : {err}", nl: "Kan de helppagina niet openen: {err}", de: "Konnte die Hilfeseite nicht öffnen: {err}" }
    opened_folder: { en: "Opened {path} ({instruments} instruments, {scales} scales).", fr: "Ouvert : {path} ({instruments} instruments, {scales} gammes).", nl: "Geopend: {path} ({instruments} instrumenten, {scales} schalen).", de: "Geöffnet: {path} ({instruments} Instrumente, {scales} Skalen)." }
    saved_path: { en: "Saved {path}", fr: "Enregistré : {path}", nl: "Opgeslagen: {path}", de: "Gespeichert: {path}" }
    saved_2010: { en: "Saved 2010 format to {path}", fr: "Format 2010 enregistré dans {path}", nl: "2010-formaat opgeslagen in {path}", de: "2010-Format gespeichert unter {path}" }
    could_not_open: { en: "Could not open {name}: {err}", fr: "Impossible d'ouvrir {name} : {err}", nl: "Kan {name} niet openen: {err}", de: "Konnte {name} nicht öffnen: {err}" }
    book_query_invalid: { en: "the address is not a relative or http(s) link to a .book file", fr: "l'adresse n'est pas un lien relatif ou http(s) vers un fichier .book", nl: "het adres is geen relatieve of http(s)-link naar een .book-bestand", de: "die Adresse ist kein relativer oder http(s)-Link auf eine .book-Datei" }
    could_not_open_utf8: { en: "Could not open {name}: the file is not UTF-8", fr: "Impossible d'ouvrir {name} : le fichier n'est pas en UTF-8", nl: "Kan {name} niet openen: het bestand is geen UTF-8", de: "Konnte {name} nicht öffnen: die Datei ist kein UTF-8" }
    could_not_encode: { en: "Could not encode the book: {err}", fr: "Impossible d'encoder le carton d'orgue : {err}", nl: "Kan het boek niet coderen: {err}", de: "Konnte das Buch nicht kodieren: {err}" }
    could_not_save: { en: "Could not save: {err}", fr: "Impossible d'enregistrer : {err}", nl: "Kan niet opslaan: {err}", de: "Konnte nicht speichern: {err}" }
    could_not_open_folder: { en: "Could not open folder: {err}", fr: "Impossible d'ouvrir le dossier : {err}", nl: "Kan de map niet openen: {err}", de: "Konnte den Ordner nicht öffnen: {err}" }
    could_not_restore: { en: "Could not restore shipped scales: {err}", fr: "Impossible de restaurer les gammes fournies : {err}", nl: "Kan de meegeleverde schalen niet herstellen: {err}", de: "Konnte die mitgelieferten Skalen nicht wiederherstellen: {err}" }
    could_not_list_scales: { en: "Could not list scales: {err}", fr: "Impossible de lister les gammes : {err}", nl: "Kan de schalen niet opsommen: {err}", de: "Konnte die Skalen nicht auflisten: {err}" }
    could_not_list_instruments: { en: "Could not list instruments: {err}", fr: "Impossible de lister les instruments : {err}", nl: "Kan de instrumenten niet opsommen: {err}", de: "Konnte die Instrumente nicht auflisten: {err}" }
    could_not_play: { en: "Could not play: {err}", fr: "Impossible de jouer : {err}", nl: "Kan niet afspelen: {err}", de: "Konnte nicht abspielen: {err}" }
    could_not_merge: { en: "Could not merge overlaps: {err}", fr: "Impossible de fusionner les chevauchements : {err}", nl: "Kan overlappingen niet samenvoegen: {err}", de: "Konnte Überlappungen nicht zusammenführen: {err}" }
    could_not_transpose: { en: "Could not transpose: {err}", fr: "Impossible de transposer : {err}", nl: "Kan niet transponeren: {err}", de: "Konnte nicht transponieren: {err}" }
    could_not_import_midi: { en: "Could not import MIDI: {err}", fr: "Impossible d'importer le MIDI : {err}", nl: "Kan MIDI niet importeren: {err}", de: "Konnte MIDI nicht importieren: {err}" }
    edit_failed: { en: "Edit failed: {err}", fr: "La modification a échoué : {err}", nl: "Bewerking mislukt: {err}", de: "Bearbeitung fehlgeschlagen: {err}" }
    no_instrument_named: { en: "No instrument named {name} in the repository.", fr: "Aucun instrument nommé {name} dans le dépôt.", nl: "Geen instrument met de naam {name} in de verzameling.", de: "Kein Instrument namens {name} im Bestand." }
    no_playable_samples: { en: "{label} has no playable samples.", fr: "{label} n'a aucun échantillon jouable.", nl: "{label} heeft geen afspeelbare samples.", de: "{label} hat keine abspielbaren Samples." }
    instrument_ready: { en: "Instrument {name}.", fr: "Instrument {name}.", nl: "Instrument {name}.", de: "Instrument {name}." }
    playing_with: { en: "Playing with {name}.", fr: "Lecture avec {name}.", nl: "Afspelen met {name}.", de: "Wiedergabe mit {name}." }
    playing_problem: { en: "Playing. {msg}", fr: "Lecture. {msg}", nl: "Afspelen. {msg}", de: "Wiedergabe. {msg}" }
    playing_word: { en: "Playing", fr: "Lecture", nl: "Afspelen", de: "Wiedergabe" }
    issues_header: { en: "Issues ({n})", fr: "Problèmes ({n})", nl: "Problemen ({n})", de: "Hinweise ({n})" }
    issues_hint: { en: "Choose a row to show the problem. The button applies the suggested correction.", fr: "Choisissez une ligne pour voir le problème. Le bouton applique la correction proposée.", nl: "Kies een rij om het probleem te tonen. De knop past de voorgestelde correctie toe.", de: "Wählen Sie eine Zeile, um das Problem zu zeigen. Die Schaltfläche wendet die vorgeschlagene Korrektur an." }
    issue_look: { en: "Show on the book", fr: "Voir sur le carton d'orgue", nl: "Tonen op het boek", de: "Auf dem Buch zeigen" }
    issue_reduce: { en: "Reduce hole", fr: "Raccourcir le trou", nl: "Gat inkorten", de: "Loch kürzen" }
    issue_reduce_all: { en: "Reduce overlapping holes", fr: "Raccourcir les trous qui se chevauchent", nl: "Overlappende gaten inkorten", de: "Überlappende Löcher kürzen" }
    issue_lengthen: { en: "Lengthen hole", fr: "Allonger le trou", nl: "Gat verlengen", de: "Loch verlängern" }
    issue_widen_gap: { en: "Shorten hole", fr: "Raccourcir le trou", nl: "Gat inkorten", de: "Loch kürzen" }
    issue_reduced: { en: "Reduced the overlapping hole.", fr: "Trou chevauchant raccourci.", nl: "Overlappend gat ingekort.", de: "Überlappendes Loch gekürzt." }
    issue_reduced_all: { en: "Reduced overlapping holes.", fr: "Trous chevauchants raccourcis.", nl: "Overlappende gaten ingekort.", de: "Überlappende Löcher gekürzt." }
    issue_lengthened: { en: "Lengthened the short hole.", fr: "Trou trop court allongé.", nl: "Te kort gat verlengd.", de: "Zu kurzes Loch verlängert." }
    issue_widened: { en: "Shortened the hole so the gap fits.", fr: "Trou raccourci pour que l'intervalle tienne.", nl: "Gat ingekort zodat de tussenruimte past.", de: "Loch gekürzt, damit die Lücke passt." }
    issue_cannot_fix: { en: "This hole cannot take that correction. Merge the overlaps or edit it by hand.", fr: "Ce trou ne peut pas recevoir cette correction. Fusionnez les chevauchements ou modifiez-le à la main.", nl: "Dit gat kan die correctie niet krijgen. Voeg de overlappingen samen of bewerk het met de hand.", de: "Dieses Loch kann diese Korrektur nicht aufnehmen. Führen Sie die Überlappungen zusammen oder bearbeiten Sie es von Hand." }
    leftover_header: { en: "Notes with no track ({n})", fr: "Notes sans piste ({n})", nl: "Noten zonder spoor ({n})", de: "Noten ohne Spur ({n})" }
    leftover_hint: { en: "These MIDI notes found no track. Choose one to show its time, then fold it or place it on the nearest track.", fr: "Ces notes MIDI n'ont trouvé aucune piste. Choisissez-en une pour voir son temps, puis repliez-la ou placez-la sur la piste la plus proche.", nl: "Deze MIDI-noten vonden geen spoor. Kies er een om de tijd te tonen, vouw ze daarna of zet ze op het dichtstbijzijnde spoor.", de: "Diese MIDI-Noten fanden keine Spur. Wählen Sie eine, um ihre Zeit zu zeigen, falten Sie sie dann oder setzen Sie sie auf die nächste Spur." }
    leftover_line: { en: "{note} · {time} · {reason}", fr: "{note} · {time} · {reason}", nl: "{note} · {time} · {reason}", de: "{note} · {time} · {reason}" }
    leftover_fold: { en: "Fold by octaves", fr: "Replier par octaves", nl: "Per octaaf vouwen", de: "Oktavweise falten" }
    leftover_nearest: { en: "Place on nearest track", fr: "Placer sur la piste la plus proche", nl: "Op het dichtstbijzijnde spoor zetten", de: "Auf die nächste Spur setzen" }
    leftover_fold_all: { en: "Fold every missing octave", fr: "Replier chaque octave absente", nl: "Elk ontbrekend octaaf vouwen", de: "Jedes fehlende Oktav falten" }
    leftover_placed: { en: "Placed {note} on {track}.", fr: "{note} placée sur {track}.", nl: "{note} op {track} gezet.", de: "{note} auf {track} gesetzt." }
    leftover_placed_all: { en: "Placed {n} leftover notes.", fr: "{n} notes restantes placées.", nl: "{n} resterende noten gezet.", de: "{n} übrige Noten gesetzt." }
    leftover_none_fit: { en: "No leftover note can be folded onto this scale.", fr: "Aucune note restante ne peut être repliée sur cette gamme.", nl: "Geen resterende noot kan op deze schaal worden gevouwen.", de: "Keine übrige Note lässt sich auf diese Skala falten." }
    tab_unmatched: { en: "{name} · {n} missing", fr: "{name} · {n} absentes", nl: "{name} · {n} ontbrekend", de: "{name} · {n} fehlend" }
    issue_hole_help: { en: "This hole is shorter than the scale allows. Lengthen it or delete it.", fr: "Ce trou est plus court que la gamme ne le permet. Allongez-le ou supprimez-le.", nl: "Dit gat is korter dan de schaal toestaat. Maak het langer of verwijder het.", de: "Dieses Loch ist kürzer, als die Skala erlaubt. Verlängern Sie es oder löschen Sie es." }
    issue_gap_help: { en: "The next hole on this track starts too soon. Move it or merge the two.", fr: "Le trou suivant sur cette piste commence trop tôt. Déplacez-le ou fusionnez les deux.", nl: "Het volgende gat op dit spoor begint te vroeg. Verplaats het of voeg de twee samen.", de: "Das nächste Loch auf dieser Spur beginnt zu früh. Verschieben Sie es oder führen Sie beide zusammen." }
    issue_overlap_help: { en: "Two holes on this track share the same time. Trim one or merge them.", fr: "Deux trous de cette piste occupent le même temps. Raccourcissez-en un ou fusionnez-les.", nl: "Twee gaten op dit spoor delen dezelfde tijd. Kort er een in of voeg ze samen.", de: "Zwei Löcher auf dieser Spur belegen dieselbe Zeit. Kürzen Sie eines oder führen Sie sie zusammen." }
    this_book: { en: "This book", fr: "Ce carton d'orgue", nl: "Dit boek", de: "Dieses Buch" }
    this_book_hint: { en: "The scale, the length, and the instrument of the open book.", fr: "La gamme, la longueur et l'instrument du carton d'orgue ouvert.", nl: "De schaal, de lengte en het instrument van het open boek.", de: "Die Skala, die Länge und das Instrument des offenen Buchs." }
    book_holes: { en: "Holes", fr: "Trous", nl: "Gaten", de: "Löcher" }
    book_instrument: { en: "Instrument", fr: "Instrument", nl: "Instrument", de: "Instrument" }
    hearing: { en: "Hearing", fr: "Écoute", nl: "Weergave", de: "Wiedergabe" }
    hearing_other: { en: "{hearing}. The file names {file}.", fr: "{hearing}. Le fichier nomme {file}.", nl: "{hearing}. Het bestand noemt {file}.", de: "{hearing}. Die Datei nennt {file}." }
    book_stays_silent: { en: "This book names no instrument, so it stays silent.", fr: "Ce carton d'orgue ne nomme aucun instrument, il reste donc silencieux.", nl: "Dit boek noemt geen instrument en blijft dus stil.", de: "Dieses Buch nennt kein Instrument und bleibt daher stumm." }
    selection_section: { en: "Selection", fr: "Sélection", nl: "Selectie", de: "Auswahl" }
    selection_hint: { en: "Shown in blue on the book.", fr: "Affichée en bleu sur le carton d'orgue.", nl: "Blauw weergegeven op het boek.", de: "Blau auf dem Buch gezeigt." }
    selection_one: { en: "One hole is selected.", fr: "Un trou est sélectionné.", nl: "Eén gat is geselecteerd.", de: "Ein Loch ist ausgewählt." }
    issue_line: { en: "{kind}: {ids}", fr: "{kind} : {ids}", nl: "{kind}: {ids}", de: "{kind}: {ids}" }
    selected_holes: { en: "Selected {n} holes", fr: "{n} trous sélectionnés", nl: "{n} gaten geselecteerd", de: "{n} Löcher ausgewählt" }
    selected_holes_sentence: { en: "Selected {n} holes.", fr: "{n} trous sélectionnés.", nl: "{n} gaten geselecteerd.", de: "{n} Löcher ausgewählt." }
    copied_holes: { en: "Copied {n} holes.", fr: "{n} trous copiés.", nl: "{n} gaten gekopieerd.", de: "{n} Löcher kopiert." }
    holes_no_track: { en: "{n} holes had no destination track.", fr: "{n} trous n'avaient pas de piste de destination.", nl: "{n} gaten hadden geen doelspoor.", de: "{n} Löcher hatten keine Zielspur." }
    transposed: { en: "Transposed {count} holes by {semitones} semitones.", fr: "{count} trous transposés de {semitones} demi-tons.", nl: "{count} gaten getransponeerd met {semitones} halve tonen.", de: "{count} Löcher um {semitones} Halbtöne transponiert." }
    transposed_stuck: { en: "Transposed {count} holes by {semitones} semitones. {stuck} stayed.", fr: "{count} trous transposés de {semitones} demi-tons. {stuck} sont restés.", nl: "{count} gaten getransponeerd met {semitones} halve tonen. {stuck} bleven liggen.", de: "{count} Löcher um {semitones} Halbtöne transponiert. {stuck} blieben." }
    imported_midi: { en: "Imported {name}. {unmatched} notes had no track.", fr: "MIDI importé : {name}. {unmatched} notes n'avaient pas de piste.", nl: "Geïmporteerd: {name}. {unmatched} noten hadden geen spoor.", de: "Importiert: {name}. {unmatched} Noten hatten keine Spur." }
    saved_scale_path: { en: "Saved scale {path}", fr: "Gamme enregistrée : {path}", nl: "Schaal opgeslagen: {path}", de: "Skala gespeichert: {path}" }
    editing_path: { en: "Editing {path}", fr: "Modification de {path}", nl: "Bewerken van {path}", de: "Bearbeiten von {path}" }
    instrument_line: { en: "Instrument {name}.", fr: "Instrument {name}.", nl: "Instrument {name}.", de: "Instrument {name}." }
    minimum_hole: { en: "minimum hole length {mm}", fr: "longueur minimale de trou {mm}", nl: "minimale gatlengte {mm}", de: "minimale Lochlänge {mm}" }
    minimum_gap: { en: "minimum gap {mm}", fr: "intervalle minimal {mm}", nl: "minimale tussenruimte {mm}", de: "minimale Lücke {mm}" }
    window_studio: { en: "APrint Studio — {name}{mark}", fr: "APrint Studio — {name}{mark}", nl: "APrint Studio — {name}{mark}", de: "APrint Studio — {name}{mark}" }
    window_studio_empty: { en: "APrint Studio{mark}", fr: "APrint Studio{mark}", nl: "APrint Studio{mark}", de: "APrint Studio{mark}" }
    open_book_hint: { en: "Open a book from the File menu.", fr: "Ouvrez un carton d'orgue par le menu Fichier.", nl: "Open een boek via het menu Bestand.", de: "Öffnen Sie ein Buch über das Menü Datei." }

    page_general: { en: "General", fr: "Général", nl: "Algemeen", de: "Allgemein" }
    page_scale: { en: "Scale", fr: "Gamme", nl: "Schaal", de: "Skala" }
    page_sounds: { en: "Sounds", fr: "Sons", nl: "Klanken", de: "Klänge" }
    page_drums: { en: "Drums", fr: "Percussions", nl: "Slagwerk", de: "Schlagzeug" }
    page_scripts: { en: "Scripts", fr: "Scripts", nl: "Scripts", de: "Skripte" }
    purpose_general: { en: "Name the instrument and attach its picture.", fr: "Nommez l'instrument et joignez son image.", nl: "Geef het instrument een naam en voeg een afbeelding toe.", de: "Benennen Sie das Instrument und fügen Sie ein Bild hinzu." }
    purpose_scale: { en: "Paper, pipe stops, and tracks. Saving the instrument stores this scale in the bundle.", fr: "Papier, jeux et pistes. Enregistrer l'instrument écrit cette gamme dans le paquet.", nl: "Papier, registers en sporen. Het instrument opslaan bewaart deze schaal in de bundel.", de: "Papier, Register und Spuren. Beim Speichern des Instruments landet diese Skala im Bündel." }
    purpose_sounds: { en: "Choose which recording plays for each note.", fr: "Choisissez quel enregistrement joue pour chaque note.", nl: "Kies welke opname voor elke noot speelt.", de: "Wählen Sie, welche Aufnahme für jede Note spielt." }
    purpose_drums: { en: "One recording for each percussion note on the scale.", fr: "Un enregistrement pour chaque note de percussion de la gamme.", nl: "Eén opname voor elke slagwerknoot van de schaal.", de: "Eine Aufnahme für jede Schlagzeugnote der Skala." }
    purpose_scripts: { en: "Scripts kept in the bundle for MIDI import and export.", fr: "Scripts conservés dans le paquet pour l'import et l'export MIDI.", nl: "Scripts in de bundel voor MIDI-import en -export.", de: "Skripte im Bündel für MIDI-Import und -Export." }

    open: { en: "Open…", fr: "Ouvrir…", nl: "Openen…", de: "Öffnen…" }
    file_open_recent_instrument: { en: "Open recent…", fr: "Ouvrir un récent…", nl: "Recent openen…", de: "Zuletzt geöffnetes öffnen…" }
    recent_empty_instruments: { en: "No recent instruments.", fr: "Aucun instrument récent.", nl: "Geen recente instrumenten.", de: "Keine zuletzt geöffneten Instrumente." }
    save_ellipsis: { en: "Save…", fr: "Enregistrer…", nl: "Opslaan…", de: "Speichern…" }
    save_as: { en: "Save as…", fr: "Enregistrer sous…", nl: "Opslaan als…", de: "Speichern unter…" }
    hover_open_dirty: { en: "Unsaved edits. Click again after the warning to discard them.", fr: "Modifications non enregistrées. Cliquez encore après l'avertissement pour les abandonner.", nl: "Niet-opgeslagen wijzigingen. Klik nogmaals na de waarschuwing om ze te verwerpen.", de: "Ungespeicherte Änderungen. Nach der Warnung erneut klicken, um sie zu verwerfen." }
    hover_open: { en: "Open an instrument bundle.", fr: "Ouvrir un paquet d'instrument.", nl: "Een instrumentbundel openen.", de: "Ein Instrumentbündel öffnen." }
    hover_save_where: { en: "Choose where to write the bundle.", fr: "Choisissez où écrire le paquet.", nl: "Kies waar de bundel wordt geschreven.", de: "Wählen Sie, wohin das Bündel geschrieben wird." }
    hover_save_write: { en: "Write the open bundle.", fr: "Écrire le paquet ouvert.", nl: "De geopende bundel schrijven.", de: "Das geöffnete Bündel schreiben." }
    hover_save_nothing: { en: "Nothing new to save.", fr: "Rien de nouveau à enregistrer.", nl: "Niets nieuws om op te slaan.", de: "Nichts Neues zu speichern." }
    hover_save_as: { en: "Write a copy to a new file.", fr: "Écrire une copie dans un nouveau fichier.", nl: "Een kopie naar een nieuw bestand schrijven.", de: "Eine Kopie in eine neue Datei schreiben." }
    unsaved_changes: { en: "Unsaved changes", fr: "Modifications non enregistrées", nl: "Niet-opgeslagen wijzigingen", de: "Ungespeicherte Änderungen" }
    saved_word: { en: "Saved", fr: "Enregistré", nl: "Opgeslagen", de: "Gespeichert" }
    window_instrument: { en: "Instrument — {name}{mark}", fr: "Instrument — {name}{mark}", nl: "Instrument — {name}{mark}", de: "Instrument — {name}{mark}" }

    identity: { en: "Identity", fr: "Identité", nl: "Identiteit", de: "Identität" }
    identity_hint: { en: "The name is the window title and is stored in the bundle.", fr: "Le nom est le titre de la fenêtre et il est stocké dans le paquet.", nl: "De naam is de venstertitel en staat in de bundel.", de: "Der Name ist der Fenstertitel und wird im Bündel gespeichert." }
    name: { en: "Name", fr: "Nom", nl: "Naam", de: "Name" }
    description: { en: "Description", fr: "Description", nl: "Beschrijving", de: "Beschreibung" }
    picture: { en: "Picture", fr: "Image", nl: "Afbeelding", de: "Bild" }
    picture_hint: { en: "A JPEG kept in the bundle.", fr: "Un JPEG conservé dans le paquet.", nl: "Een JPEG in de bundel.", de: "Ein JPEG im Bündel." }
    picture_broken: { en: "This picture could not be shown. Choose a JPEG file.", fr: "Cette image ne peut pas être affichée. Choisissez un fichier JPEG.", nl: "Deze afbeelding kan niet worden getoond. Kies een JPEG-bestand.", de: "Dieses Bild kann nicht angezeigt werden. Wählen Sie eine JPEG-Datei." }
    no_picture: { en: "No picture yet. Choose a JPEG.", fr: "Pas encore d'image. Choisissez un JPEG.", nl: "Nog geen afbeelding. Kies een JPEG.", de: "Noch kein Bild. Wählen Sie ein JPEG." }
    choose_jpeg: { en: "Choose JPEG…", fr: "Choisir un JPEG…", nl: "JPEG kiezen…", de: "JPEG wählen…" }
    replace_picture: { en: "Replace the picture with a JPEG file.", fr: "Remplacer l'image par un fichier JPEG.", nl: "De afbeelding vervangen door een JPEG-bestand.", de: "Das Bild durch eine JPEG-Datei ersetzen." }
    remove_picture: { en: "Remove picture", fr: "Retirer l'image", nl: "Afbeelding verwijderen", de: "Bild entfernen" }
    remove_picture_hover: { en: "Remove the picture from this instrument.", fr: "Retirer l'image de cet instrument.", nl: "De afbeelding van dit instrument verwijderen.", de: "Das Bild von diesem Instrument entfernen." }
    no_picture_to_remove: { en: "There is no picture to remove.", fr: "Il n'y a pas d'image à retirer.", nl: "Er is geen afbeelding om te verwijderen.", de: "Es gibt kein Bild zum Entfernen." }
    removed_picture: { en: "Removed the picture. Save the bundle to keep that.", fr: "Image retirée. Enregistrez le paquet pour conserver ce changement.", nl: "Afbeelding verwijderd. Sla de bundel op om dat te bewaren.", de: "Bild entfernt. Speichern Sie das Bündel, damit das erhalten bleibt." }
    glance: { en: "At a glance", fr: "Aperçu", nl: "Overzicht", de: "Überblick" }
    glance_hint: { en: "Change these on the Scale, Sounds, Drums, and Scripts pages.", fr: "Modifiez-les dans les pages Gamme, Sons, Percussions et Scripts.", nl: "Wijzig dit op de pagina's Schaal, Klanken, Slagwerk en Scripts.", de: "Ändern Sie das auf den Seiten Skala, Klänge, Schlagzeug und Skripte." }
    glance_scale: { en: "Scale: {name}", fr: "Gamme : {name}", nl: "Schaal: {name}", de: "Skala: {name}" }
    glance_tracks: { en: "{n} tracks", fr: "{n} pistes", nl: "{n} sporen", de: "{n} Spuren" }
    glance_groups: { en: "{n} pipe-stop groups", fr: "{n} groupes de jeux", nl: "{n} registergroepen", de: "{n} Registergruppen" }
    glance_speed: { en: "Speed {speed} mm/s", fr: "Vitesse {speed} mm/s", nl: "Snelheid {speed} mm/s", de: "Geschwindigkeit {speed} mm/s" }
    glance_samples: { en: "{n} samples in use", fr: "{n} échantillons utilisés", nl: "{n} samples in gebruik", de: "{n} Samples in Verwendung" }
    glance_drums: { en: "{n} percussion samples", fr: "{n} échantillons de percussion", nl: "{n} slagwerksamples", de: "{n} Schlagzeug-Samples" }
    glance_scripts: { en: "{n} scripts", fr: "{n} scripts", nl: "{n} scripts", de: "{n} Skripte" }

    scale_file: { en: "Scale file", fr: "Fichier de gamme", nl: "Schaalbestand", de: "Skaladatei" }
    scale_file_hint: { en: "Import replaces the scale in this instrument. Saving the instrument writes it into the bundle.", fr: "L'import remplace la gamme de cet instrument. Enregistrer l'instrument l'écrit dans le paquet.", nl: "Importeren vervangt de schaal van dit instrument. Het instrument opslaan schrijft haar in de bundel.", de: "Import ersetzt die Skala dieses Instruments. Beim Speichern des Instruments wird sie ins Bündel geschrieben." }
    import_gamme: { en: "Import .gamme…", fr: "Importer une .gamme…", nl: ".gamme importeren…", de: ".gamme importieren…" }
    import_gamme_hover: { en: "Replace the scale shown below.", fr: "Remplacer la gamme affichée ci-dessous.", nl: "De schaal hieronder vervangen.", de: "Die unten gezeigte Skala ersetzen." }
    save_gamme: { en: "Save scale as .gamme…", fr: "Enregistrer la gamme en .gamme…", nl: "Schaal opslaan als .gamme…", de: "Skala als .gamme speichern…" }
    save_gamme_hover: { en: "Write only the scale, not the samples.", fr: "Écrire seulement la gamme, pas les échantillons.", nl: "Alleen de schaal schrijven, niet de samples.", de: "Nur die Skala schreiben, nicht die Samples." }
    export_scale_pdf: { en: "Export scale PDF…", fr: "Exporter la gamme en PDF…", nl: "Schaal-PDF exporteren…", de: "Skala als PDF exportieren…" }
    export_scale_pdf_hover: { en: "A PDF of the scale drawing, at 100%. 1 mm on the page is 1 mm of the paper.", fr: "Un PDF du dessin de la gamme, à 100 %. 1 mm sur la page est 1 mm du papier.", nl: "Een PDF van de schaaltekening, op 100%. 1 mm op de pagina is 1 mm van het papier.", de: "Ein PDF der Skalenzeichnung, bei 100 %. 1 mm auf der Seite ist 1 mm des Papiers." }
    dialog_export_scale_pdf: { en: "Export scale PDF", fr: "Exporter la gamme en PDF", nl: "Schaal-PDF exporteren", de: "Skala als PDF exportieren" }
    scale_pdf_hint: { en: "One page holds the scale drawing at 100%, so the paper keeps its millimetre size.", fr: "Une page tient le dessin de la gamme à 100 %, pour que le papier garde sa taille en millimètres.", nl: "Eén pagina houdt de schaaltekening op 100%, zodat het papier zijn millimetermaat houdt.", de: "Eine Seite hält die Skalenzeichnung bei 100 %, damit das Papier seine Millimetergröße behält." }
    scale_pdf_real: { en: "100%. 1 mm on the page is 1 mm of the scale.", fr: "100 %. 1 mm sur la page est 1 mm de la gamme.", nl: "100%. 1 mm op de pagina is 1 mm van de schaal.", de: "100 %. 1 mm auf der Seite ist 1 mm der Skala." }
    scale_pdf_too_big: { en: "The scale drawing is {along} mm by {width} mm and this page has {usable_w} mm by {usable_h} mm. The PDF stays at 100%. Use a larger page: {formats}.", fr: "Le dessin de la gamme fait {along} mm sur {width} mm et cette page offre {usable_w} mm sur {usable_h} mm. Le PDF reste à 100 %. Prenez une page plus grande : {formats}.", nl: "De schaaltekening is {along} mm bij {width} mm en deze pagina heeft {usable_w} mm bij {usable_h} mm. De PDF blijft op 100%. Gebruik een grotere pagina: {formats}.", de: "Die Skalenzeichnung ist {along} mm mal {width} mm und diese Seite hat {usable_w} mm mal {usable_h} mm. Das PDF bleibt bei 100 %. Nehmen Sie eine größere Seite: {formats}." }
    scale_pdf_too_big_none: { en: "The scale drawing is {along} mm by {width} mm and this page has {usable_w} mm by {usable_h} mm. The PDF stays at 100%. No A4, A3, or Letter page is large enough.", fr: "Le dessin de la gamme fait {along} mm sur {width} mm et cette page offre {usable_w} mm sur {usable_h} mm. Le PDF reste à 100 %. Aucune page A4, A3 ou Letter n'est assez grande.", nl: "De schaaltekening is {along} mm bij {width} mm en deze pagina heeft {usable_w} mm bij {usable_h} mm. De PDF blijft op 100%. Geen A4-, A3- of Letter-pagina is groot genoeg.", de: "Die Skalenzeichnung ist {along} mm mal {width} mm und diese Seite hat {usable_w} mm mal {usable_h} mm. Das PDF bleibt bei 100 %. Keine A4-, A3- oder Letter-Seite ist groß genug." }
    saved_scale_pdf: { en: "Saved the scale PDF to {path}.", fr: "PDF de la gamme enregistré dans {path}.", nl: "Schaal-PDF opgeslagen in {path}.", de: "Skalen-PDF gespeichert unter {path}." }
    could_not_write_scale_pdf: { en: "Could not write the scale PDF: {err}", fr: "Impossible d'écrire le PDF de la gamme : {err}", nl: "Kan de schaal-PDF niet schrijven: {err}", de: "Konnte das Skalen-PDF nicht schreiben: {err}" }
    dialog_import_scale: { en: "Import scale", fr: "Importer une gamme", nl: "Schaal importeren", de: "Skala importieren" }
    dialog_picture: { en: "Instrument picture", fr: "Image de l'instrument", nl: "Instrumentafbeelding", de: "Instrumentbild" }
    dialog_open_instrument: { en: "Open instrument", fr: "Ouvrir un instrument", nl: "Instrument openen", de: "Instrument öffnen" }
    dialog_save_instrument: { en: "Save instrument", fr: "Enregistrer l'instrument", nl: "Instrument opslaan", de: "Instrument speichern" }
    filter_bundle: { en: "Instrument bundle", fr: "Paquet d'instrument", nl: "Instrumentbundel", de: "Instrumentbündel" }
    filter_scale: { en: "Scale", fr: "Gamme", nl: "Schaal", de: "Skala" }
    filter_jpeg: { en: "JPEG", fr: "JPEG", nl: "JPEG", de: "JPEG" }
    filter_wav: { en: "WAV", fr: "WAV", nl: "WAV", de: "WAV" }

    scale_section: { en: "Scale", fr: "Gamme", nl: "Schaal", de: "Skala" }
    scale_hint: { en: "The name is written into the gamme file.", fr: "Le nom est écrit dans le fichier gamme.", nl: "De naam wordt in het gamme-bestand geschreven.", de: "Der Name wird in die Gamme-Datei geschrieben." }
    notes: { en: "Notes", fr: "Notes", nl: "Notities", de: "Notizen" }
    track_count_hint: { en: "{n} tracks. Insert and remove them on the Tracks tab.", fr: "{n} pistes. Insérez-les et retirez-les dans l'onglet Pistes.", nl: "{n} sporen. Voeg ze toe of verwijder ze op het tabblad Sporen.", de: "{n} Spuren. Einfügen und Entfernen steht im Tab Spuren." }
    scale_tab_checks: { en: "Checks", fr: "Contrôles", nl: "Controles", de: "Prüfungen" }
    paper: { en: "Paper", fr: "Papier", nl: "Papier", de: "Papier" }
    paper_hint: { en: "Positions are millimetres. Speed is millimetres per second.", fr: "Les positions sont en millimètres. La vitesse est en millimètres par seconde.", nl: "Posities zijn millimeters. Snelheid is millimeters per seconde.", de: "Positionen sind Millimeter. Die Geschwindigkeit ist Millimeter pro Sekunde." }
    field_width: { en: "Width", fr: "Largeur", nl: "Breedte", de: "Breite" }
    field_first_track: { en: "First track", fr: "Première piste", nl: "Eerste spoor", de: "Erste Spur" }
    field_between: { en: "Between tracks", fr: "Entre les pistes", nl: "Tussen sporen", de: "Zwischen Spuren" }
    field_perforation: { en: "Perforation", fr: "Perforation", nl: "Perforatie", de: "Perforation" }
    hint_width: { en: "Width of the paper strip.", fr: "Largeur de la bande de papier.", nl: "Breedte van de papierstrook.", de: "Breite des Papierstreifens." }
    hint_first_track: { en: "Distance from the left edge of the paper to track 0.", fr: "Distance du bord gauche du papier à la piste 0.", nl: "Afstand van de linkerrand van het papier tot spoor 0.", de: "Abstand vom linken Papierrand zu Spur 0." }
    hint_between: { en: "Distance from one track axis to the next.", fr: "Distance d'un axe de piste au suivant.", nl: "Afstand van de ene spooras naar de volgende.", de: "Abstand von einer Spurachse zur nächsten." }
    hint_perforation: { en: "Width of a hole across the paper.", fr: "Largeur d'un trou en travers du papier.", nl: "Breedte van een gat dwars op het papier.", de: "Breite eines Lochs quer zum Papier." }
    hint_speed: { en: "How fast the book moves.", fr: "Vitesse de défilement du carton d'orgue.", nl: "Hoe snel het boek beweegt.", de: "Wie schnell sich das Buch bewegt." }
    hole_checks: { en: "Hole checks", fr: "Contrôles des trous", nl: "Gatcontroles", de: "Lochprüfungen" }
    hole_checks_hint: { en: "The book window reports holes that break these limits.", fr: "La fenêtre du carton d'orgue signale les trous qui dépassent ces limites.", nl: "Het boekvenster meldt gaten die deze grenzen overschrijden.", de: "Das Buchfenster meldet Löcher, die diese Grenzen verletzen." }
    minimum_hole_length: { en: "Minimum hole length", fr: "Longueur minimale d'un trou", nl: "Minimale gatlengte", de: "Minimale Lochlänge" }
    minimum_hole_hint: { en: "A shorter hole is reported in the book window.", fr: "Un trou plus court est signalé dans la fenêtre du carton d'orgue.", nl: "Een korter gat wordt gemeld in het boekvenster.", de: "Ein kürzeres Loch wird im Buchfenster gemeldet." }
    minimum_gap_label: { en: "Minimum gap", fr: "Intervalle minimal", nl: "Minimale tussenruimte", de: "Minimale Lücke" }
    minimum_gap_hint: { en: "A smaller gap between two holes on the same track is reported in the book window.", fr: "Un intervalle plus petit entre deux trous de la même piste est signalé dans la fenêtre du carton d'orgue.", nl: "Een kleinere tussenruimte tussen twee gaten op hetzelfde spoor wordt gemeld in het boekvenster.", de: "Eine kleinere Lücke zwischen zwei Löchern derselben Spur wird im Buchfenster gemeldet." }
    pipe_stops_hint: { en: "A note track can belong to a group. A register track turns a stop on or off.", fr: "Une piste de note peut appartenir à un groupe. Une piste de registre allume ou éteint un jeu.", nl: "Een nootspoor kan bij een groep horen. Een registerspoor zet een register aan of uit.", de: "Eine Notenspur kann zu einer Gruppe gehören. Eine Registerspur schaltet ein Register ein oder aus." }
    no_groups: { en: "No pipe-stop groups yet. Add one below.", fr: "Pas encore de groupe de jeux. Ajoutez-en un ci-dessous.", nl: "Nog geen registergroepen. Voeg er hieronder een toe.", de: "Noch keine Registergruppen. Fügen Sie unten eine hinzu." }
    group_name: { en: "Group name", fr: "Nom du groupe", nl: "Groepsnaam", de: "Gruppenname" }
    no_stops: { en: "This group has no stops yet.", fr: "Ce groupe n'a pas encore de jeu.", nl: "Deze groep heeft nog geen registers.", de: "Diese Gruppe hat noch keine Register." }
    stop_label: { en: "Stop", fr: "Jeu", nl: "Register", de: "Register" }
    register: { en: "Register", fr: "Registre", nl: "Register", de: "Register" }
    register_hover: { en: "A register track can turn this stop on or off. It then has its own samples.", fr: "Une piste de registre peut allumer ou éteindre ce jeu. Il a alors ses propres échantillons.", nl: "Een registerspoor kan dit register aan of uit zetten. Het heeft dan eigen samples.", de: "Eine Registerspur kann dieses Register ein- oder ausschalten. Es hat dann eigene Samples." }
    remove_stop: { en: "Remove stop", fr: "Retirer le jeu", nl: "Register verwijderen", de: "Register entfernen" }
    remove_stop_hover: { en: "Remove this stop from the group.", fr: "Retirer ce jeu du groupe.", nl: "Dit register uit de groep verwijderen.", de: "Dieses Register aus der Gruppe entfernen." }
    add_stop: { en: "Add stop", fr: "Ajouter un jeu", nl: "Register toevoegen", de: "Register hinzufügen" }
    add_stop_hover: { en: "Add a stop to this group.", fr: "Ajouter un jeu à ce groupe.", nl: "Een register aan deze groep toevoegen.", de: "Ein Register zu dieser Gruppe hinzufügen." }
    remove_group: { en: "Remove group", fr: "Retirer le groupe", nl: "Groep verwijderen", de: "Gruppe entfernen" }
    remove_group_hover: { en: "Remove this group and its stops. Tracks that name it keep the name.", fr: "Retirer ce groupe et ses jeux. Les pistes qui le nomment gardent le nom.", nl: "Deze groep en haar registers verwijderen. Sporen die de naam gebruiken houden de naam.", de: "Diese Gruppe und ihre Register entfernen. Spuren, die den Namen nennen, behalten ihn." }
    new_group: { en: "New group", fr: "Nouveau groupe", nl: "Nieuwe groep", de: "Neue Gruppe" }
    add_pipe_group: { en: "Add pipe-stop group", fr: "Ajouter un groupe de jeux", nl: "Registergroep toevoegen", de: "Registergruppe hinzufügen" }
    add_pipe_group_hover: { en: "Add a pipe-stop group.", fr: "Ajouter un groupe de jeux.", nl: "Een registergroep toevoegen.", de: "Eine Registergruppe hinzufügen." }
    type_group_first: { en: "Type a group name first.", fr: "Saisissez d'abord un nom de groupe.", nl: "Typ eerst een groepsnaam.", de: "Geben Sie zuerst einen Gruppennamen ein." }
    tracks: { en: "Tracks", fr: "Pistes", nl: "Sporen", de: "Spuren" }
    tracks_hint: { en: "Track 0 is the first row of the book.", fr: "La piste 0 est la première rangée du carton d'orgue.", nl: "Spoor 0 is de eerste rij van het boek.", de: "Spur 0 ist die erste Reihe des Buchs." }
    scale_drawing: { en: "Scale drawing", fr: "Dessin de la gamme", nl: "Schaaltekening", de: "Skalenzeichnung" }
    scale_drawing_hint: { en: "The paper at its millimetre size. Each band is a track.", fr: "Le papier à sa taille en millimètres. Chaque bande est une piste.", nl: "Het papier op millimetermaat. Elke band is een spoor.", de: "Das Papier in Millimetergröße. Jedes Band ist eine Spur." }
    scale_drawing_hover: { en: "Point at a track on the right half. Click it to select it. Ctrl and the wheel zoom.", fr: "Pointez une piste sur la moitié droite. Cliquez pour la sélectionner. Ctrl et la molette zooment.", nl: "Wijs een spoor aan op de rechterhelft. Klik om het te kiezen. Ctrl en het wiel zoomen.", de: "Zeigen Sie auf eine Spur in der rechten Hälfte. Klicken Sie, um sie zu wählen. Strg und das Rad zoomen." }
    scale_zoom: { en: "Zoom", fr: "Zoom", nl: "Zoom", de: "Zoom" }
    scale_zoom_hover: { en: "1 draws the paper at life size.", fr: "1 dessine le papier à taille réelle.", nl: "1 tekent het papier op ware grootte.", de: "1 zeichnet das Papier in Originalgröße." }
    scale_zoom_in_hover: { en: "Draw the paper larger.", fr: "Dessiner le papier plus grand.", nl: "Het papier groter tekenen.", de: "Das Papier größer zeichnen." }
    scale_zoom_out_hover: { en: "Draw the paper smaller.", fr: "Dessiner le papier plus petit.", nl: "Het papier kleiner tekenen.", de: "Das Papier kleiner zeichnen." }
    scale_fit_hover: { en: "Fit the paper in the drawing.", fr: "Ajuster le papier dans le dessin.", nl: "Het papier in de tekening passen.", de: "Das Papier in die Zeichnung einpassen." }
    scale_reference: { en: "Reference", fr: "Talon", nl: "Referentie", de: "Referenz" }
    scale_info_tracks: { en: "{n} tracks", fr: "{n} pistes", nl: "{n} sporen", de: "{n} Spuren" }
    scale_info_stops: { en: "Pipe stops", fr: "Jeux", nl: "Registers", de: "Register" }
    scale_info_group: { en: "{n}  {name}", fr: "{n}  {name}", nl: "{n}  {name}", de: "{n}  {name}" }
    scale_info_group_stops: { en: "{n}  {name} ({stops})", fr: "{n}  {name} ({stops})", nl: "{n}  {name} ({stops})", de: "{n}  {name} ({stops})" }
    scale_contact_none: { en: "none", fr: "aucun", nl: "geen", de: "keiner" }
    scale_map_hint: { en: "Point at a note track to mark that pitch. Click it to extend the selected sample.", fr: "Pointez une piste de note pour marquer cette hauteur. Cliquez pour étendre l'échantillon sélectionné.", nl: "Wijs een nootspoor aan om die toonhoogte te markeren. Klik om de gekozen sample te verlengen.", de: "Zeigen Sie auf eine Notenspur, um diese Tonhöhe zu markieren. Klicken Sie, um das gewählte Sample zu verlängern." }
    insert_track: { en: "Insert empty track", fr: "Insérer une piste vide", nl: "Leeg spoor invoegen", de: "Leere Spur einfügen" }
    insert_track_hover: { en: "Insert an empty track after the selected one.", fr: "Insérer une piste vide après celle qui est sélectionnée.", nl: "Een leeg spoor invoegen na het geselecteerde.", de: "Eine leere Spur nach der ausgewählten einfügen." }
    track_limit: { en: "A scale has at most 300 tracks.", fr: "Une gamme a au plus 300 pistes.", nl: "Een schaal heeft hoogstens 300 sporen.", de: "Eine Skala hat höchstens 300 Spuren." }
    remove_track: { en: "Remove track", fr: "Retirer la piste", nl: "Spoor verwijderen", de: "Spur entfernen" }
    select_track_first: { en: "Select a track first.", fr: "Sélectionnez d'abord une piste.", nl: "Selecteer eerst een spoor.", de: "Wählen Sie zuerst eine Spur." }
    keep_one_track: { en: "A scale keeps at least one track.", fr: "Une gamme garde au moins une piste.", nl: "Een schaal houdt minstens één spoor.", de: "Eine Skala behält mindestens eine Spur." }
    remove_track_hover: { en: "Remove the selected track.", fr: "Retirer la piste sélectionnée.", nl: "Het geselecteerde spoor verwijderen.", de: "Die ausgewählte Spur entfernen." }
    add_several: { en: "Add several notes", fr: "Ajouter plusieurs notes", nl: "Meerdere noten toevoegen", de: "Mehrere Noten hinzufügen" }
    add_several_hint: { en: "Appends note tracks at the end of the scale, one per step from the starting note.", fr: "Ajoute des pistes de notes à la fin de la gamme, une par degré à partir de la note de départ.", nl: "Voegt nootsporen toe aan het eind van de schaal, één per stap vanaf de beginnoot.", de: "Hängt Notenspuren an das Ende der Skala, eine pro Schritt ab der Startnote." }
    from_note: { en: "From", fr: "Depuis", nl: "Vanaf", de: "Ab" }
    count: { en: "Count", fr: "Nombre", nl: "Aantal", de: "Anzahl" }
    pipe_stop: { en: "Pipe stop", fr: "Jeu", nl: "Register", de: "Register" }
    none_choice: { en: "None", fr: "Aucun", nl: "Geen", de: "Keins" }
    insert_notes: { en: "Insert notes", fr: "Insérer les notes", nl: "Noten invoegen", de: "Noten einfügen" }
    insert_notes_hover: { en: "Add these notes after the last track.", fr: "Ajouter ces notes après la dernière piste.", nl: "Deze noten na het laatste spoor toevoegen.", de: "Diese Noten nach der letzten Spur hinzufügen." }
    select_track_to_edit: { en: "Select a track in the list to edit it.", fr: "Sélectionnez une piste dans la liste pour la modifier.", nl: "Selecteer een spoor in de lijst om het te bewerken.", de: "Wählen Sie eine Spur in der Liste, um sie zu bearbeiten." }
    track_heading: { en: "Track {index}", fr: "Piste {index}", nl: "Spoor {index}", de: "Spur {index}" }
    track_silent: { en: "This track has no holes.", fr: "Cette piste n'a pas de trous.", nl: "Dit spoor heeft geen gaten.", de: "Diese Spur hat keine Löcher." }
    kind_empty: { en: "Empty", fr: "Vide", nl: "Leeg", de: "Leer" }
    kind_note: { en: "Note", fr: "Note", nl: "Noot", de: "Note" }
    kind_percussion: { en: "Percussion", fr: "Percussion", nl: "Slagwerk", de: "Schlagzeug" }
    kind_register_on: { en: "Register on", fr: "Registre ouvert", nl: "Register aan", de: "Register an" }
    kind_register_off: { en: "Register off", fr: "Registre fermé", nl: "Register uit", de: "Register aus" }
    note_label: { en: "Note", fr: "Note", nl: "Noot", de: "Note" }
    turns_on: { en: "Turns this stop on.", fr: "Allume ce jeu.", nl: "Zet dit register aan.", de: "Schaltet dieses Register ein." }
    group_label: { en: "Group", fr: "Groupe", nl: "Groep", de: "Gruppe" }
    turns_off: { en: "Turns stops off. Group ALL turns every stop off.", fr: "Éteint les jeux. Le groupe ALL éteint tous les jeux.", nl: "Zet registers uit. Groep ALL zet elk register uit.", de: "Schaltet Register aus. Die Gruppe ALL schaltet jedes Register aus." }
    delay: { en: "Delay", fr: "Retard", nl: "Vertraging", de: "Verzögerung" }
    delay_hint: { en: "Millimetres of paper before this hole takes effect.", fr: "Millimètres de papier avant que ce trou agisse.", nl: "Millimeters papier voordat dit gat ingaat.", de: "Millimeter Papier, bevor dieses Loch wirkt." }
    length: { en: "Length", fr: "Longueur", nl: "Lengte", de: "Länge" }
    length_hint: { en: "How long the hole stays open, in millimetres.", fr: "Durée d'ouverture du trou, en millimètres.", nl: "Hoe lang het gat open blijft, in millimeters.", de: "Wie lange das Loch offen bleibt, in Millimetern." }
    more_about: { en: "More about this scale", fr: "Plus sur cette gamme", nl: "Meer over deze schaal", de: "Mehr zu dieser Skala" }
    more_about_hint: { en: "Contact, progress, and extra properties. Inverted view places the reference edge on the book.", fr: "Contact, avancement et propriétés supplémentaires. La vue inversée place le talon sur le carton d'orgue.", nl: "Contact, voortgang en extra eigenschappen. De omgekeerde weergave plaatst de referentierand op het boek.", de: "Kontakt, Fortschritt und weitere Eigenschaften. Die umgekehrte Ansicht setzt die Referenzkante auf das Buch." }
    contact: { en: "Contact", fr: "Contact", nl: "Contact", de: "Kontakt" }
    contact_hover: { en: "Who to reach about this scale.", fr: "Qui contacter au sujet de cette gamme.", nl: "Wie te bereiken over deze schaal.", de: "Wen man zu dieser Skala erreichen kann." }
    state: { en: "State", fr: "État", nl: "Status", de: "Status" }
    state_hover: { en: "How far this scale has been prepared.", fr: "Avancement de la préparation de cette gamme.", nl: "Hoe ver deze schaal is voorbereid.", de: "Wie weit diese Skala vorbereitet ist." }
    state_not_set: { en: "Not set", fr: "Non défini", nl: "Niet ingesteld", de: "Nicht gesetzt" }
    state_in_progress: { en: "In progress", fr: "En cours", nl: "Bezig", de: "In Arbeit" }
    state_completed: { en: "Completed", fr: "Terminé", nl: "Voltooid", de: "Abgeschlossen" }
    rendering: { en: "Rendering", fr: "Rendu", nl: "Weergave", de: "Darstellung" }
    rendering_hover: { en: "Name of a rendering stored with the scale.", fr: "Nom d'un rendu stocké avec la gamme.", nl: "Naam van een weergave die bij de schaal hoort.", de: "Name einer mit der Skala gespeicherten Darstellung." }
    inverted_view: { en: "Inverted view", fr: "Vue inversée", nl: "Omgekeerde weergave", de: "Umgekehrte Ansicht" }
    inverted_hover: { en: "Puts the reference edge at the bottom of the book. Off, that edge stays at the top.", fr: "Place le talon en bas du carton d'orgue. Sinon, ce bord reste en haut.", nl: "Zet de referentierand onderaan het boek. Uit blijft die rand bovenaan.", de: "Setzt die Referenzkante an den unteren Rand des Buchs. Aus bleibt diese Kante oben." }
    extra_properties: { en: "Extra properties", fr: "Propriétés supplémentaires", nl: "Extra eigenschappen", de: "Weitere Eigenschaften" }
    extra_properties_hint: { en: "Kept with the scale when you save.", fr: "Conservées avec la gamme quand vous enregistrez.", nl: "Blijven bij de schaal als u opslaat.", de: "Bleiben bei der Skala, wenn Sie speichern." }
    remove: { en: "Remove", fr: "Retirer", nl: "Verwijderen", de: "Entfernen" }
    new_property: { en: "New property", fr: "Nouvelle propriété", nl: "Nieuwe eigenschap", de: "Neue Eigenschaft" }
    add_property: { en: "Add property", fr: "Ajouter la propriété", nl: "Eigenschap toevoegen", de: "Eigenschaft hinzufügen" }
    add_property_hover: { en: "Add this property.", fr: "Ajouter cette propriété.", nl: "Deze eigenschap toevoegen.", de: "Diese Eigenschaft hinzufügen." }
    type_property_first: { en: "Type a property name first.", fr: "Saisissez d'abord un nom de propriété.", nl: "Typ eerst een eigenschapsnaam.", de: "Geben Sie zuerst einen Eigenschaftsnamen ein." }
    scale_needs_name: { en: "The scale needs a name. Type one to keep this change.", fr: "La gamme a besoin d'un nom. Saisissez-en un pour garder ce changement.", nl: "De schaal heeft een naam nodig. Typ er een om deze wijziging te houden.", de: "Die Skala braucht einen Namen. Geben Sie einen ein, damit diese Änderung bleibt." }
    must_be_positive: { en: "{field} must be greater than zero. The previous value is still in use.", fr: "{field} doit être supérieur à zéro. La valeur précédente est encore utilisée.", nl: "{field} moet groter zijn dan nul. De vorige waarde blijft in gebruik.", de: "{field} muss größer als null sein. Der vorherige Wert bleibt in Verwendung." }
    scale_needs_track: { en: "A scale needs at least one track.", fr: "Une gamme a besoin d'au moins une piste.", nl: "Een schaal heeft minstens één spoor nodig.", de: "Eine Skala braucht mindestens eine Spur." }

    show: { en: "Show", fr: "Afficher", nl: "Tonen", de: "Zeigen" }
    sounds_scope: { en: "Everything below is for this stop.", fr: "Tout ce qui suit concerne ce jeu.", nl: "Alles hieronder hoort bij dit register.", de: "Alles darunter gilt für dieses Register." }
    for_stop: { en: "For {stop}", fr: "Pour {stop}", nl: "Voor {stop}", de: "Für {stop}" }
    keyboard: { en: "Keyboard", fr: "Clavier", nl: "Klavier", de: "Klaviatur" }
    sound_group_long: { en: "DEFAULT plays on every note. A group's DEFAULT plays that group. A named stop plays only while that stop is on.", fr: "DEFAULT joue sur chaque note. Le DEFAULT d'un groupe joue ce groupe. Un jeu nommé ne joue que pendant qu'il est allumé.", nl: "DEFAULT speelt op elke noot. De DEFAULT van een groep speelt die groep. Een genoemd register speelt alleen terwijl het aan staat.", de: "DEFAULT spielt auf jeder Note. Das DEFAULT einer Gruppe spielt diese Gruppe. Ein benanntes Register spielt nur, solange es an ist." }
    plays_every: { en: "Plays on every note.", fr: "Joue sur chaque note.", nl: "Speelt op elke noot.", de: "Spielt auf jeder Note." }
    plays_group: { en: "Plays on every note of {group}.", fr: "Joue sur chaque note de {group}.", nl: "Speelt op elke noot van {group}.", de: "Spielt auf jeder Note von {group}." }
    plays_while: { en: "Plays on {group} while {stop} is on.", fr: "Joue sur {group} pendant que {stop} est allumé.", nl: "Speelt op {group} terwijl {stop} aan staat.", de: "Spielt auf {group}, solange {stop} an ist." }
    samples_under_name: { en: "Samples stored under this name.", fr: "Échantillons stockés sous ce nom.", nl: "Samples opgeslagen onder deze naam.", de: "Samples, die unter diesem Namen gespeichert sind." }
    samples: { en: "Samples", fr: "Échantillons", nl: "Samples", de: "Samples" }
    samples_hint: { en: "Select one to edit its name, range, and loop.", fr: "Sélectionnez-en un pour modifier son nom, son étendue et sa boucle.", nl: "Selecteer er een om naam, bereik en lus te bewerken.", de: "Wählen Sie eines, um Name, Bereich und Schleife zu bearbeiten." }
    where_it_plays: { en: "Where it plays", fr: "Où il joue", nl: "Waar het speelt", de: "Wo es spielt" }
    where_it_plays_hint: { en: "Drag across the keys to set the selected sample. Click a scale note to extend that range.", fr: "Glissez sur les touches pour régler l'échantillon sélectionné. Cliquez une note de la gamme pour étendre l'étendue.", nl: "Sleep over de toetsen om de geselecteerde sample in te stellen. Klik een schaalnoot om dat bereik te verlengen.", de: "Über die Tasten ziehen, um das gewählte Sample zu setzen. Eine Skalennote anklicken, um den Bereich zu verlängern." }
    no_note: { en: "no note", fr: "aucune note", nl: "geen noot", de: "keine Note" }
    marked_note: { en: "Marked note: {marked}.", fr: "Note marquée : {marked}.", nl: "Gemarkeerde noot: {marked}.", de: "Markierte Note: {marked}." }
    no_samples_here: { en: "No samples on this pipe stop. Add one under New sample.", fr: "Aucun échantillon sur ce jeu. Ajoutez-en un sous Nouvel échantillon.", nl: "Geen samples op dit register. Voeg er een toe bij Nieuw sample.", de: "Keine Samples auf diesem Register. Fügen Sie eines unter Neues Sample hinzu." }
    no_range: { en: "No range", fr: "Pas d'étendue", nl: "Geen bereik", de: "Kein Bereich" }
    sample_row: { en: "{name}   {range}   root {root}", fr: "{name}   {range}   fondamentale {root}", nl: "{name}   {range}   grondtoon {root}", de: "{name}   {range}   Grundton {root}" }
    select_sample: { en: "Select a sample to edit it.", fr: "Sélectionnez un échantillon pour le modifier.", nl: "Selecteer een sample om hem te bewerken.", de: "Wählen Sie ein Sample, um es zu bearbeiten." }
    root: { en: "Root", fr: "Fondamentale", nl: "Grondtoon", de: "Grundton" }
    root_hover: { en: "The pitch this recording was made at.", fr: "La hauteur à laquelle cet enregistrement a été fait.", nl: "De toonhoogte waarop deze opname is gemaakt.", de: "Die Tonhöhe, in der diese Aufnahme gemacht wurde." }
    to_note: { en: "to", fr: "à", nl: "tot", de: "bis" }
    loop_label: { en: "Loop", fr: "Boucle", nl: "Lus", de: "Schleife" }
    loop_hover: { en: "Repeats from the start sample to the end sample.", fr: "Répète de l'échantillon de début à l'échantillon de fin.", nl: "Herhaalt van het beginsample tot het eindsample.", de: "Wiederholt vom Startsample bis zum Endsample." }
    loop_start: { en: "Start", fr: "Début", nl: "Begin", de: "Start" }
    loop_start_hover: { en: "First sample of the loop.", fr: "Premier échantillon de la boucle.", nl: "Eerste sample van de lus.", de: "Erstes Sample der Schleife." }
    loop_end: { en: "End", fr: "Fin", nl: "Einde", de: "Ende" }
    loop_end_hover: { en: "Last sample of the loop.", fr: "Dernier échantillon de la boucle.", nl: "Laatste sample van de lus.", de: "Letztes Sample der Schleife." }
    move_sample_hover: { en: "Move this sample to another pipe stop.", fr: "Déplacer cet échantillon vers un autre jeu.", nl: "Dit sample naar een ander register verplaatsen.", de: "Dieses Sample auf ein anderes Register verschieben." }
    clear_range: { en: "Clear range", fr: "Effacer l'étendue", nl: "Bereik wissen", de: "Bereich löschen" }
    clear_range_hover: { en: "Keep the sample here, and leave it out of the saved bundle.", fr: "Garder l'échantillon ici, et le laisser hors du paquet enregistré.", nl: "Het sample hier houden en het uit de opgeslagen bundel laten.", de: "Das Sample hier behalten und es aus dem gespeicherten Bündel lassen." }
    remove_sample: { en: "Remove sample", fr: "Retirer l'échantillon", nl: "Sample verwijderen", de: "Sample entfernen" }
    remove_this_sample: { en: "Remove this sample", fr: "Retirer cet échantillon", nl: "Dit sample verwijderen", de: "Dieses Sample entfernen" }
    remove_sample_confirm_hover: { en: "Delete this recording from the instrument.", fr: "Supprimer cet enregistrement de l'instrument.", nl: "Deze opname uit het instrument verwijderen.", de: "Diese Aufnahme aus dem Instrument löschen." }
    remove_sample_ask_hover: { en: "Asks once more before deleting.", fr: "Demande une confirmation avant de supprimer.", nl: "Vraagt nog een keer voordat het wordt verwijderd.", de: "Fragt noch einmal, bevor gelöscht wird." }
    cleared_range: { en: "Cleared the range. The sample stays in the list and is left out of the saved bundle.", fr: "Étendue effacée. L'échantillon reste dans la liste et n'est pas écrit dans le paquet.", nl: "Bereik gewist. Het sample blijft in de lijst en komt niet in de opgeslagen bundel.", de: "Bereich gelöscht. Das Sample bleibt in der Liste und fehlt im gespeicherten Bündel." }
    removed_sample: { en: "Removed the sample.", fr: "Échantillon retiré.", nl: "Sample verwijderd.", de: "Sample entfernt." }
    confirm_remove_sample: { en: "Click Remove this sample to delete it.", fr: "Cliquez sur Retirer cet échantillon pour le supprimer.", nl: "Klik op Dit sample verwijderen om het te wissen.", de: "Klicken Sie auf Dieses Sample entfernen, um es zu löschen." }
    new_sample: { en: "New sample", fr: "Nouvel échantillon", nl: "Nieuw sample", de: "Neues Sample" }
    add_wav: { en: "Add WAV…", fr: "Ajouter un WAV…", nl: "WAV toevoegen…", de: "WAV hinzufügen…" }
    add_wav_hover: { en: "Choose a WAV file for this pipe stop.", fr: "Choisissez un fichier WAV pour ce jeu.", nl: "Kies een WAV-bestand voor dit register.", de: "Wählen Sie eine WAV-Datei für dieses Register." }
    not_on_scale: { en: "Not on this scale", fr: "Absent de cette gamme", nl: "Niet op deze schaal", de: "Nicht auf dieser Skala" }
    not_on_scale_hint: { en: "These recordings use a note the scale no longer has.", fr: "Ces enregistrements utilisent une note que la gamme n'a plus.", nl: "Deze opnamen gebruiken een noot die de schaal niet meer heeft.", de: "Diese Aufnahmen nutzen eine Note, die die Skala nicht mehr hat." }
    delete_recording: { en: "Delete this recording.", fr: "Supprimer cet enregistrement.", nl: "Deze opname verwijderen.", de: "Diese Aufnahme löschen." }
    no_percussion: { en: "This scale has no percussion tracks. On the Scale page, set a track to Percussion.", fr: "Cette gamme n'a pas de piste de percussion. Dans la page Gamme, mettez une piste en Percussion.", nl: "Deze schaal heeft geen slagwerksporen. Zet op de pagina Schaal een spoor op Slagwerk.", de: "Diese Skala hat keine Schlagzeugspuren. Setzen Sie auf der Seite Skala eine Spur auf Schlagzeug." }
    plays_when_punched: { en: "Plays when this percussion note is punched.", fr: "Joue quand cette note de percussion est perforée.", nl: "Speelt wanneer deze slagwerknoot is geperforeerd.", de: "Spielt, wenn diese Schlagzeugnote gestanzt ist." }
    no_recording_yet: { en: "No recording yet.", fr: "Pas encore d'enregistrement.", nl: "Nog geen opname.", de: "Noch keine Aufnahme." }
    replace_wav: { en: "Replace WAV…", fr: "Remplacer le WAV…", nl: "WAV vervangen…", de: "WAV ersetzen…" }
    assign_wav: { en: "Assign WAV…", fr: "Assigner un WAV…", nl: "WAV toewijzen…", de: "WAV zuweisen…" }
    assign_wav_hover: { en: "Choose a WAV for this percussion note.", fr: "Choisissez un WAV pour cette note de percussion.", nl: "Kies een WAV voor deze slagwerknoot.", de: "Wählen Sie ein WAV für diese Schlagzeugnote." }
    clear: { en: "Clear", fr: "Effacer", nl: "Wissen", de: "Löschen" }
    clear_recording_hover: { en: "Remove the recording for this note.", fr: "Retirer l'enregistrement de cette note.", nl: "De opname van deze noot verwijderen.", de: "Die Aufnahme dieser Note entfernen." }
    nothing_to_clear: { en: "There is no recording to clear.", fr: "Il n'y a pas d'enregistrement à effacer.", nl: "Er is geen opname om te wissen.", de: "Es gibt keine Aufnahme zum Löschen." }
    cleared_percussion: { en: "Cleared the percussion sample for {note}.", fr: "Échantillon de percussion effacé pour {note}.", nl: "Slagwerksample gewist voor {note}.", de: "Schlagzeug-Sample gelöscht für {note}." }
    no_scripts: { en: "No scripts in this bundle yet.", fr: "Pas encore de script dans ce paquet.", nl: "Nog geen scripts in deze bundel.", de: "Noch keine Skripte in diesem Bündel." }
    script_fallback: { en: "Script", fr: "Script", nl: "Script", de: "Skript" }
    script_use: { en: "Use", fr: "Usage", nl: "Gebruik", de: "Verwendung" }
    script_hint: { en: "Written back into the bundle when you save.", fr: "Réécrit dans le paquet quand vous enregistrez.", nl: "Wordt in de bundel geschreven als u opslaat.", de: "Wird beim Speichern ins Bündel geschrieben." }
    script_body: { en: "Script", fr: "Script", nl: "Script", de: "Skript" }
    remove_script: { en: "Remove script", fr: "Retirer le script", nl: "Script verwijderen", de: "Skript entfernen" }
    remove_script_hover: { en: "Remove this script from the bundle.", fr: "Retirer ce script du paquet.", nl: "Dit script uit de bundel verwijderen.", de: "Dieses Skript aus dem Bündel entfernen." }
    add_import_script: { en: "Add import script", fr: "Ajouter un script d'import", nl: "Importscript toevoegen", de: "Importskript hinzufügen" }
    add_import_hover: { en: "A script that reads MIDI into a book.", fr: "Un script qui lit un MIDI vers un carton d'orgue.", nl: "Een script dat MIDI in een boek leest.", de: "Ein Skript, das MIDI in ein Buch liest." }
    add_export_script: { en: "Add export script", fr: "Ajouter un script d'export", nl: "Exportscript toevoegen", de: "Exportskript hinzufügen" }
    add_export_hover: { en: "A script that writes a book out to MIDI.", fr: "Un script qui écrit un carton d'orgue vers un MIDI.", nl: "Een script dat een boek naar MIDI schrijft.", de: "Ein Skript, das ein Buch nach MIDI schreibt." }
    picture_alt: { en: "Instrument picture", fr: "Image de l'instrument", nl: "Instrumentafbeelding", de: "Instrumentbild" }

    unsaved_open: { en: "This instrument has unsaved edits. Open again to discard them.", fr: "Cet instrument a des modifications non enregistrées. Ouvrez encore pour les abandonner.", nl: "Dit instrument heeft niet-opgeslagen wijzigingen. Open nogmaals om ze te verwerpen.", de: "Dieses Instrument hat ungespeicherte Änderungen. Erneut öffnen, um sie zu verwerfen." }
    unsaved_open_recent: { en: "This instrument has unsaved edits. Choose that recent instrument again to discard them.", fr: "Cet instrument a des modifications non enregistrées. Choisissez encore cet instrument récent pour les abandonner.", nl: "Dit instrument heeft niet-opgeslagen wijzigingen. Kies dat recente instrument nogmaals om ze te verwerpen.", de: "Dieses Instrument hat ungespeicherte Änderungen. Wählen Sie dieses zuletzt geöffnete Instrument erneut, um sie zu verwerfen." }
    opened_path: { en: "Opened {path}", fr: "Ouvert : {path}", nl: "Geopend: {path}", de: "Geöffnet: {path}" }
    could_not_open_bundle: { en: "Could not open the bundle: {err}", fr: "Impossible d'ouvrir le paquet : {err}", nl: "Kan de bundel niet openen: {err}", de: "Konnte das Bündel nicht öffnen: {err}" }
    saved_bundle_omitted: { en: "Saved {path}. {omitted} samples without a range were left out of the file.", fr: "Enregistré : {path}. {omitted} échantillons sans étendue ont été laissés hors du fichier.", nl: "Opgeslagen: {path}. {omitted} samples zonder bereik zijn uit het bestand gelaten.", de: "Gespeichert: {path}. {omitted} Samples ohne Bereich wurden nicht in die Datei geschrieben." }
    could_not_save_bundle: { en: "Could not save the bundle: {err}", fr: "Impossible d'enregistrer le paquet : {err}", nl: "Kan de bundel niet opslaan: {err}", de: "Konnte das Bündel nicht speichern: {err}" }
    could_not_read_picture: { en: "Could not read the picture: {err}", fr: "Impossible de lire l'image : {err}", nl: "Kan de afbeelding niet lezen: {err}", de: "Konnte das Bild nicht lesen: {err}" }
    picture_must_be_jpeg: { en: "The picture must be a JPEG.", fr: "L'image doit être un JPEG.", nl: "De afbeelding moet een JPEG zijn.", de: "Das Bild muss ein JPEG sein." }
    picture_loaded: { en: "Picture loaded from {path}.", fr: "Image chargée depuis {path}.", nl: "Afbeelding geladen uit {path}.", de: "Bild geladen aus {path}." }
    could_not_read_scale: { en: "Could not read the scale: {err}", fr: "Impossible de lire la gamme : {err}", nl: "Kan de schaal niet lezen: {err}", de: "Konnte die Skala nicht lesen: {err}" }
    replaced_scale: { en: "Replaced the scale from {path}.", fr: "Gamme remplacée depuis {path}.", nl: "Schaal vervangen vanuit {path}.", de: "Skala ersetzt aus {path}." }
    could_not_write_scale: { en: "Could not write the scale: {err}", fr: "Impossible d'écrire la gamme : {err}", nl: "Kan de schaal niet schrijven: {err}", de: "Konnte die Skala nicht schreiben: {err}" }
    saved_scale_to: { en: "Saved the scale to {path}.", fr: "Gamme enregistrée dans {path}.", nl: "Schaal opgeslagen in {path}.", de: "Skala gespeichert unter {path}." }
    could_not_read_wav: { en: "Could not read the WAV: {err}", fr: "Impossible de lire le WAV : {err}", nl: "Kan de WAV niet lezen: {err}", de: "Konnte das WAV nicht lesen: {err}" }
    not_a_wav: { en: "The file is not a WAV.", fr: "Le fichier n'est pas un WAV.", nl: "Het bestand is geen WAV.", de: "Die Datei ist kein WAV." }
    assigned_percussion: { en: "Assigned a percussion sample to {note}.", fr: "Échantillon de percussion assigné à {note}.", nl: "Slagwerksample toegewezen aan {note}.", de: "Schlagzeug-Sample zugewiesen an {note}." }
    added_sample_on: { en: "Added the sample on {group}. Drag a range on the keys, or click a note on the scale.", fr: "Échantillon ajouté sur {group}. Glissez une étendue sur les touches, ou cliquez une note de la gamme.", nl: "Sample toegevoegd op {group}. Sleep een bereik op de toetsen, of klik een noot op de schaal.", de: "Sample hinzugefügt auf {group}. Ziehen Sie einen Bereich auf den Tasten, oder klicken Sie eine Note der Skala." }
    track_note_group: { en: "{index}  {note}  {group}", fr: "{index}  {note}  {group}", nl: "{index}  {note}  {group}", de: "{index}  {note}  {group}" }
    track_note: { en: "{index}  {note}", fr: "{index}  {note}", nl: "{index}  {note}", de: "{index}  {note}" }
    track_percussion_line: { en: "{index}  {kind}  {note}", fr: "{index}  {kind}  {note}", nl: "{index}  {kind}  {note}", de: "{index}  {kind}  {note}" }
    track_register_on_line: { en: "{index}  {kind}  {group} {stop}", fr: "{index}  {kind}  {group} {stop}", nl: "{index}  {kind}  {group} {stop}", de: "{index}  {kind}  {group} {stop}" }
    track_register_off_line: { en: "{index}  {kind}  {group}", fr: "{index}  {kind}  {group}", nl: "{index}  {kind}  {group}", de: "{index}  {kind}  {group}" }
    range_hover: { en: "The notes this sample answers. Drag the keys, or click notes on the scale.", fr: "Les notes auxquelles cet échantillon répond. Glissez les touches, ou cliquez des notes de la gamme.", nl: "De noten waarop dit sample antwoordt. Sleep de toetsen, of klik noten op de schaal.", de: "Die Noten, auf die dieses Sample antwortet. Ziehen Sie die Tasten, oder klicken Sie Noten der Skala." }
    added_notes: { en: "Added {n} notes from {note}.", fr: "{n} notes ajoutées à partir de {note}.", nl: "{n} noten toegevoegd vanaf {note}.", de: "{n} Noten hinzugefügt ab {note}." }
    stopped_at_limit: { en: " Stopped at 300 tracks or at {note}.", fr: " Arrêt à 300 pistes ou à {note}.", nl: " Gestopt bij 300 sporen of bij {note}.", de: " Gestoppt bei 300 Spuren oder bei {note}." }
    notes_ceiling: { en: "Notes only go up to {note}. Choose a lower starting note.", fr: "Les notes ne vont que jusqu'à {note}. Choisissez une note de départ plus basse.", nl: "Noten gaan maar tot {note}. Kies een lagere beginnoot.", de: "Noten gehen nur bis {note}. Wählen Sie eine tiefere Startnote." }
    scripts_and_transformations: { en: "Scripts and transformations", fr: "Scripts et transformations", nl: "Scripts en transformaties", de: "Skripte und Transformationen" }
    colors_stay_out: { en: "Colors are a display overlay and stay out of the file.", fr: "Les couleurs sont un calque d'affichage et restent hors du fichier.", nl: "Kleuren zijn een weergavelaag en blijven buiten het bestand.", de: "Farben sind eine Anzeigeebene und bleiben außerhalb der Datei." }
    selected_sample: { en: "Selected sample", fr: "Échantillon sélectionné", nl: "Geselecteerd sample", de: "Ausgewähltes Sample" }
    recording_plays: { en: "This recording plays on the range below.", fr: "Cet enregistrement joue sur l'étendue ci-dessous.", nl: "Deze opname speelt op het bereik hieronder.", de: "Diese Aufnahme spielt auf dem Bereich unten." }
    use_range: { en: "Use this range", fr: "Utiliser cette étendue", nl: "Dit bereik gebruiken", de: "Diesen Bereich verwenden" }
    use_range_hover: { en: "A sample without a range stays in this list and is left out of the saved bundle.", fr: "Un échantillon sans étendue reste dans cette liste et n'est pas écrit dans le paquet.", nl: "Een sample zonder bereik blijft in deze lijst en komt niet in de opgeslagen bundel.", de: "Ein Sample ohne Bereich bleibt in dieser Liste und fehlt im gespeicherten Bündel." }
    new_sample_hint: { en: "Choose a WAV. It starts on its root note.", fr: "Choisissez un WAV. Il commence sur sa note fondamentale.", nl: "Kies een WAV. Het begint op zijn grondtoon.", de: "Wählen Sie ein WAV. Es beginnt auf seinem Grundton." }

    recog_title: { en: "Recognition — {name}", fr: "Reconnaissance — {name}", nl: "Herkenning — {name}", de: "Erkennung — {name}" }
    recog_wait: { en: "Wait until the current job finishes.", fr: "Attendez la fin du travail en cours.", nl: "Wacht tot de huidige taak klaar is.", de: "Warten Sie, bis die laufende Arbeit fertig ist." }
    recog_picture: { en: "Picture", fr: "Image", nl: "Beeld", de: "Bild" }
    recog_picture_hint: { en: "Open a .bookimage, then choose the scale and paint labels.", fr: "Ouvrez un .bookimage, puis choisissez la gamme et peignez les étiquettes.", nl: "Open een .bookimage, kies daarna de schaal en schilder labels.", de: "Öffnen Sie eine .bookimage, wählen Sie dann die Skala und malen Sie Markierungen." }
    recog_open_image: { en: "Open book image…", fr: "Ouvrir une image de carton…", nl: "Boekbeeld openen…", de: "Buchbild öffnen…" }
    recog_open_image_hover: { en: "Open a .bookimage, or a PNG or JPEG of the carton.", fr: "Ouvrir un .bookimage, ou un PNG ou JPEG du carton.", nl: "Een .bookimage openen, of een PNG of JPEG van het karton.", de: "Eine .bookimage öffnen, oder ein PNG oder JPEG des Kartons." }
    recog_open_first: { en: "Open a book image first.", fr: "Ouvrez d'abord une image de carton.", nl: "Open eerst een boekbeeld.", de: "Öffnen Sie zuerst ein Buchbild." }
    recog_carton: { en: "Carton", fr: "Carton", nl: "Karton", de: "Karton" }
    recog_joined: { en: "{tiles} tiles joined, {width}×{height} px", fr: "{tiles} tuiles jointes, {width}×{height} px", nl: "{tiles} tegels samengevoegd, {width}×{height} px", de: "{tiles} Kacheln verbunden, {width}×{height} px" }
    recog_end_to_start: { en: "Scanned from the end", fr: "Numérisé depuis la fin", nl: "Vanaf het einde gescand", de: "Vom Ende numerisiert" }
    recog_end_to_start_hover: { en: "Puts the start of the carton on the left when the scan runs from the end back to the start.", fr: "Place le début du carton à gauche quand la numérisation va de la fin vers le début.", nl: "Zet het begin van het karton links als de scan van het einde naar het begin loopt.", de: "Setzt den Anfang des Kartons nach links, wenn die Aufnahme vom Ende zum Anfang läuft." }
    recog_turned_end: { en: "The strip runs from the end back to the start. The beginning is on the left.", fr: "La bande va de la fin vers le début. Le début est à gauche.", nl: "De strook loopt van het einde naar het begin. Het begin staat links.", de: "Der Streifen läuft vom Ende zum Anfang. Der Anfang ist links." }
    recog_turned_file: { en: "The strip runs as it was scanned. The first tile is on the left.", fr: "La bande suit le fichier. La première tuile est à gauche.", nl: "De strook volgt het bestand. De eerste tegel staat links.", de: "Der Streifen folgt der Datei. Die erste Kachel ist links." }
    recog_turn_failed: { en: "The strip could not be turned.", fr: "La bande n'a pas pu être retournée.", nl: "De strook kon niet worden omgedraaid.", de: "Der Streifen konnte nicht gewendet werden." }
    recog_truth_holes: { en: "{n} truth holes on this strip", fr: "{n} trous de référence sur cette bande", nl: "{n} waarheidsgaten op deze strook", de: "{n} Referenzlöcher auf diesem Streifen" }
    recog_no_truth: { en: "No truth book was loaded.", fr: "Aucun carton d'orgue de référence n'a été chargé.", nl: "Er is geen waarheidsboek geladen.", de: "Es wurde kein Referenzbuch geladen." }
    recog_labels: { en: "Labels", fr: "Étiquettes", nl: "Labels", de: "Markierungen" }
    recog_labels_hint: { en: "Paint a hole and some paper. Green is a hole and red is paper.", fr: "Peignez un trou et du papier. Le vert est un trou, le rouge est le papier.", nl: "Schilder een gat en wat papier. Groen is een gat en rood is papier.", de: "Malen Sie ein Loch und etwas Papier. Grün ist ein Loch, rot ist Papier." }
    recog_hole: { en: "Hole", fr: "Trou", nl: "Gat", de: "Loch" }
    recog_paper: { en: "Paper", fr: "Papier", nl: "Papier", de: "Papier" }
    recog_erase: { en: "Erase", fr: "Effacer", nl: "Wissen", de: "Radieren" }
    recog_brush: { en: "Brush (px)", fr: "Pinceau (px)", nl: "Penseel (px)", de: "Pinsel (px)" }
    recog_hole_px: { en: "Hole labels  {n} px", fr: "Étiquettes de trou  {n} px", nl: "Gatlabels  {n} px", de: "Lochmarkierungen  {n} px" }
    recog_paper_px: { en: "Paper labels  {n} px", fr: "Étiquettes de papier  {n} px", nl: "Papierlabels  {n} px", de: "Papiermarkierungen  {n} px" }
    recog_stamp: { en: "Stamp truth holes", fr: "Tamponner les trous de référence", nl: "Waarheidsgaten stempelen", de: "Referenzlöcher stempeln" }
    recog_no_truth_here: { en: "No truth holes fall on this strip.", fr: "Aucun trou de référence ne tombe sur cette bande.", nl: "Er vallen geen waarheidsgaten op deze strook.", de: "Auf diesem Streifen liegt kein Referenzloch." }
    recog_fill: { en: "Fill unmarked tracks with paper", fr: "Remplir les pistes non marquées avec du papier", nl: "Ongemarkeerde sporen met papier vullen", de: "Unmarkierte Spuren mit Papier füllen" }
    recog_clear: { en: "Clear labels", fr: "Effacer les étiquettes", nl: "Labels wissen", de: "Markierungen löschen" }
    recog_no_labels: { en: "There are no labels.", fr: "Il n'y a pas d'étiquette.", nl: "Er zijn geen labels.", de: "Es gibt keine Markierungen." }
    recog_scale: { en: "Scale", fr: "Gamme", nl: "Schaal", de: "Skala" }
    recog_scale_hint: { en: "The gamme places the tracks. An inverted gamme draws track 0 on the other edge.", fr: "La gamme place les pistes. Une gamme inversée dessine la piste 0 sur l'autre bord.", nl: "De schaal plaatst de sporen. Een omgekeerde schaal tekent spoor 0 aan de andere rand.", de: "Die Skala setzt die Spuren. Eine umgekehrte Skala zeichnet Spur 0 an den anderen Rand." }
    recog_instrument: { en: "Instrument", fr: "Instrument", nl: "Instrument", de: "Instrument" }
    recog_from_book: { en: "From the carton book", fr: "Depuis le carton d'orgue", nl: "Uit het kartonboek", de: "Aus dem Kartonbuch" }
    recog_open_gamme: { en: "Open gamme…", fr: "Ouvrir une gamme…", nl: "Schaal openen…", de: "Skala öffnen…" }
    recog_inverted: { en: "Inverted view", fr: "Vue inversée", nl: "Omgekeerde weergave", de: "Umgekehrte Ansicht" }
    recog_book: { en: "Book", fr: "Carton d'orgue", nl: "Boek", de: "Buch" }
    recog_book_hint: { en: "Gold holes sit on the carton. Drag a hole to move it, or drag empty paper to add one.", fr: "Les trous dorés sont sur le carton. Glissez un trou pour le déplacer, ou glissez sur le papier vide pour en ajouter un.", nl: "Gouden gaten liggen op het karton. Sleep een gat om het te verplaatsen, of sleep op leeg papier om er een toe te voegen.", de: "Goldene Löcher liegen auf dem Karton. Ziehen Sie ein Loch, um es zu verschieben, oder ziehen Sie auf leeres Papier, um eines hinzuzufügen." }
    recog_edit: { en: "Edit holes", fr: "Éditer les trous", nl: "Gaten bewerken", de: "Löcher bearbeiten" }
    recog_holes_in_book: { en: "{n} holes in the book", fr: "{n} trous dans le carton d'orgue", nl: "{n} gaten in het boek", de: "{n} Löcher im Buch" }
    recog_save: { en: "Save book", fr: "Enregistrer le carton d'orgue", nl: "Boek opslaan", de: "Buch speichern" }
    recog_open_studio: { en: "Open in the book window", fr: "Ouvrir dans la fenêtre du carton d'orgue", nl: "Openen in het boekvenster", de: "Im Buchfenster öffnen" }
    recog_open_studio_hover: { en: "Opens this book in the main window, with the usual tools.", fr: "Ouvre ce carton d'orgue dans la fenêtre principale, avec les outils habituels.", nl: "Opent dit boek in het hoofdvenster, met de gewone gereedschappen.", de: "Öffnet dieses Buch im Hauptfenster, mit den üblichen Werkzeugen." }
    recog_open_studio_empty: { en: "The book has no holes yet.", fr: "Le carton d'orgue n'a pas encore de trou.", nl: "Het boek heeft nog geen gaten.", de: "Das Buch hat noch keine Löcher." }
    recog_opened_here: { en: "Opened {name} in the book window.", fr: "Ouvert dans la fenêtre du carton d'orgue : {name}.", nl: "Geopend in het boekvenster: {name}.", de: "Im Buchfenster geöffnet: {name}." }
    recog_in_studio: { en: "Opened {name} from recognition.", fr: "Ouvert depuis la reconnaissance : {name}.", nl: "Geopend vanuit de herkenning: {name}.", de: "Aus der Erkennung geöffnet: {name}." }
    recog_nothing_undo: { en: "Nothing to undo.", fr: "Rien à annuler.", nl: "Niets om ongedaan te maken.", de: "Nichts rückgängig zu machen." }
    recog_train: { en: "Train", fr: "Apprendre", nl: "Trainen", de: "Trainieren" }
    recog_train_hint: { en: "5×5 contrast is the default: a faint hole is wider than one pixel, and the useful signal is the change across the window. A patch gives every grey sample. The fit uses the labels anywhere on the strip, then reads the whole strip.", fr: "Le contraste 5×5 est le choix par défaut : un trou pâle est plus large qu'un pixel, et le signal utile est le changement dans la fenêtre. Une fenêtre donne chaque niveau de gris. L'ajustement utilise les étiquettes de toute la bande, puis lit toute la bande.", nl: "5×5 contrast is de standaard: een vaag gat is breder dan één pixel, en het bruikbare signaal is de verandering in het venster. Een veld geeft elk grijs monster. De passing gebruikt de labels van de hele strook, en leest daarna de hele strook.", de: "5×5 Kontrast ist die Vorgabe: ein blasses Loch ist breiter als ein Pixel, und das nützliche Signal ist die Änderung im Fenster. Ein Ausschnitt gibt jeden Grauwert. Die Anpassung nutzt die Markierungen des ganzen Streifens und liest dann den ganzen Streifen." }
    recog_model: { en: "Model", fr: "Modèle", nl: "Model", de: "Modell" }
    recog_model_contrast5: { en: "5×5 contrast", fr: "Contraste 5×5", nl: "5×5 contrast", de: "5×5 Kontrast" }
    recog_model_contrast3: { en: "3×3 contrast", fr: "Contraste 3×3", nl: "3×3 contrast", de: "3×3 Kontrast" }
    recog_model_patch5: { en: "5×5 patch", fr: "Fenêtre 5×5", nl: "5×5 veld", de: "5×5 Ausschnitt" }
    recog_model_patch3: { en: "3×3 patch", fr: "Fenêtre 3×3", nl: "3×3 veld", de: "3×3 Ausschnitt" }
    recog_model_contrast5_hover: { en: "Centre, the inner mean, the window mean, and the change across five pixels.", fr: "Centre, moyenne intérieure, moyenne de la fenêtre, et le changement sur cinq pixels.", nl: "Midden, het binnenste gemiddelde, het venstergemiddelde, en de verandering over vijf pixels.", de: "Mitte, innerer Mittelwert, Fenstermittelwert und die Änderung über fünf Pixel." }
    recog_model_contrast3_hover: { en: "Centre, the mean, and the change across three pixels.", fr: "Centre, moyenne, et le changement sur trois pixels.", nl: "Midden, het gemiddelde, en de verandering over drie pixels.", de: "Mitte, Mittelwert und die Änderung über drei Pixel." }
    recog_model_patch5_hover: { en: "The twenty-five grey samples around the pixel.", fr: "Les vingt-cinq niveaux de gris autour du pixel.", nl: "De vijfentwintig grijswaarden rond de pixel.", de: "Die fünfundzwanzig Grauwerte um das Pixel." }
    recog_model_patch3_hover: { en: "The nine grey samples around the pixel.", fr: "Les neuf niveaux de gris autour du pixel.", nl: "De negen grijswaarden rond de pixel.", de: "Die neun Grauwerte um das Pixel." }
    recog_model_changed: { en: "The model changed. Train and read to use it.", fr: "Le modèle a changé. Apprenez et lisez pour l'utiliser.", nl: "Het model is veranderd. Train en lees om het te gebruiken.", de: "Das Modell hat sich geändert. Trainieren und lesen Sie, um es zu verwenden." }
    recog_need_labels: { en: "Paint a hole label and a paper label first.", fr: "Peignez d'abord une étiquette de trou et une étiquette de papier.", nl: "Schilder eerst een gatlabel en een papierlabel.", de: "Malen Sie zuerst eine Loch- und eine Papiermarkierung." }
    recog_epochs: { en: "Epochs", fr: "Époques", nl: "Epochs", de: "Epochen" }
    recog_rate: { en: "Learning rate", fr: "Taux d'apprentissage", nl: "Leersnelheid", de: "Lernrate" }
    recog_train_read: { en: "Train and read", fr: "Apprendre et lire", nl: "Trainen en lezen", de: "Trainieren und lesen" }
    recog_stop: { en: "Stop", fr: "Arrêter", nl: "Stoppen", de: "Stopp" }
    recog_nothing_running: { en: "Nothing is running.", fr: "Rien n'est en cours.", nl: "Er loopt niets.", de: "Es läuft nichts." }
    recog_result: { en: "Result", fr: "Résultat", nl: "Resultaat", de: "Ergebnis" }
    recog_result_hint: { en: "Pixels are the network above the decision. Tracks average those pixels on the scale. Holes are the runs kept from the tracks.", fr: "Les pixels sont le réseau au-dessus de la décision. Les pistes font la moyenne de ces pixels sur la gamme. Les trous sont les suites gardées sur les pistes.", nl: "Pixels zijn het netwerk boven de beslissing. Sporen middelen die pixels op de schaal. Gaten zijn de reeksen die van de sporen blijven.", de: "Pixel sind das Netz über der Entscheidung. Spuren mitteln diese Pixel auf der Skala. Löcher sind die Läufe, die von den Spuren bleiben." }
    recog_layer_pixels: { en: "Pixels", fr: "Pixels", nl: "Pixels", de: "Pixel" }
    recog_layer_tracks: { en: "Tracks", fr: "Pistes", nl: "Sporen", de: "Spuren" }
    recog_layer_holes: { en: "Holes", fr: "Trous", nl: "Gaten", de: "Löcher" }
    recog_pixels_hover: { en: "Pixels the network puts above the decision. A wash here means the labels are not enough.", fr: "Pixels que le réseau place au-dessus de la décision. Un voile ici veut dire que les étiquettes ne suffisent pas.", nl: "Pixels die het netwerk boven de beslissing zet. Een waas hier betekent dat de labels niet volstaan.", de: "Pixel, die das Netz über die Entscheidung setzt. Ein Schleier hier heißt, dass die Markierungen nicht reichen." }
    recog_tracks_hover: { en: "Where the scale's track average is above the decision. This is the pixel-to-hole step.", fr: "Là où la moyenne de la piste, selon la gamme, dépasse la décision. C'est le passage du pixel au trou.", nl: "Waar het spoorgemiddelde van de schaal boven de beslissing ligt. Dit is de stap van pixel naar gat.", de: "Wo der Spurmittelwert der Skala über der Entscheidung liegt. Das ist der Schritt vom Pixel zum Loch." }
    recog_holes_hover: { en: "The holes the reader kept, after the minimum length.", fr: "Les trous que le lecteur a gardés, après la longueur minimale.", nl: "De gaten die de lezer hield, na de minimale lengte.", de: "Die Löcher, die der Leser behielt, nach der Mindestlänge." }
    recog_pixels_above: { en: "{n} pixels above the decision", fr: "{n} pixels au-dessus de la décision", nl: "{n} pixels boven de beslissing", de: "{n} Pixel über der Entscheidung" }
    recog_tracks_above: { en: "{n} track columns above the decision", fr: "{n} colonnes de piste au-dessus de la décision", nl: "{n} spoorkolommen boven de beslissing", de: "{n} Spurspalten über der Entscheidung" }
    recog_decision: { en: "Decision (0–255)", fr: "Décision (0–255)", nl: "Beslissing (0–255)", de: "Entscheidung (0–255)" }
    recog_minimum: { en: "Minimum (mm)", fr: "Minimum (mm)", nl: "Minimum (mm)", de: "Minimum (mm)" }
    recog_no_column: { en: "No column reached the decision. Lower the decision.", fr: "Aucune colonne n'a atteint la décision. Abaissez la décision.", nl: "Geen kolom haalde de beslissing. Verlaag de beslissing.", de: "Keine Spalte erreichte die Entscheidung. Senken Sie die Entscheidung." }
    recog_train_prompt: { en: "Train to read the strip and score it.", fr: "Apprenez pour lire la bande et la noter.", nl: "Train om de strook te lezen en te scoren.", de: "Trainieren Sie, um den Streifen zu lesen und zu bewerten." }
    recog_stale: { en: "Labels changed. Train again to refresh this score.", fr: "Les étiquettes ont changé. Apprenez à nouveau pour rafraîchir cette note.", nl: "Labels zijn veranderd. Train opnieuw om deze score te vernieuwen.", de: "Markierungen haben sich geändert. Trainieren Sie erneut, um diese Wertung zu erneuern." }
    recog_precision: { en: "Precision", fr: "Précision", nl: "Precisie", de: "Genauigkeit" }
    recog_recall: { en: "Recall", fr: "Rappel", nl: "Terugroep", de: "Trefferquote" }
    recog_matched: { en: "Matched", fr: "Appariés", nl: "Overeenkomend", de: "Getroffen" }
    recog_median: { en: "Median length error", fr: "Erreur médiane de longueur", nl: "Mediane lengtefout", de: "Medianer Längenfehler" }
    recog_found_kept: { en: "Found {found}, kept {kept}", fr: "Trouvés {found}, gardés {kept}", nl: "Gevonden {found}, gehouden {kept}", de: "Gefunden {found}, behalten {kept}" }
    recog_loss: { en: "Loss {start} → {end}", fr: "Perte {start} → {end}", nl: "Verlies {start} → {end}", de: "Verlust {start} → {end}" }
    recog_fit_pixels: { en: "Fit on {holes} hole and {paper} paper pixels.", fr: "Ajusté sur {holes} pixels de trou et {paper} pixels de papier.", nl: "Gepast op {holes} gatpixels en {paper} papierpixels.", de: "Angepasst an {holes} Lochpixel und {paper} Papierpixel." }
    recog_score_all: { en: "Score all cartons", fr: "Noter tous les cartons", nl: "Alle kartons scoren", de: "Alle Kartons bewerten" }
    recog_set_name: { en: "2021-04 numerisations", fr: "2021-04 numérisations", nl: "2021-04 numerisations", de: "2021-04 Numerisationen" }
    recog_loaded: { en: "Loaded one strip, {tiles} tiles joined. Pan to move, then paint a hole and some paper.", fr: "Une bande chargée, {tiles} tuiles jointes. Déplacez la vue, puis peignez un trou et du papier.", nl: "Eén strook geladen, {tiles} tegels samengevoegd. Schuif de weergave, en schilder dan een gat en wat papier.", de: "Ein Streifen geladen, {tiles} Kacheln verbunden. Verschieben Sie die Ansicht, dann malen Sie ein Loch und etwas Papier." }
    recog_diverged: { en: "The fit diverged. Lower the learning rate and train again.", fr: "L'ajustement a divergé. Abaissez le taux et apprenez à nouveau.", nl: "De passing liep uiteen. Verlaag de leersnelheid en train opnieuw.", de: "Die Anpassung lief auseinander. Senken Sie die Lernrate und trainieren Sie erneut." }
    recog_epoch: { en: "Epoch {done} of {target}, loss {loss}", fr: "Époque {done} sur {target}, perte {loss}", nl: "Epoch {done} van {target}, verlies {loss}", de: "Epoche {done} von {target}, Verlust {loss}" }
    recog_reading: { en: "Reading the strip…", fr: "Lecture de la bande…", nl: "Strook wordt gelezen…", de: "Streifen wird gelesen…" }
    recog_scored: { en: "Scored {n} cartons.", fr: "{n} cartons notés.", nl: "{n} kartons gescoord.", de: "{n} Kartons bewertet." }
    recog_scoring: { en: "Scoring {name}, {n} of {total}.", fr: "Notation de {name}, {n} sur {total}.", nl: "Scoren van {name}, {n} van {total}.", de: "Bewerten von {name}, {n} von {total}." }
    recog_training: { en: "Training…", fr: "Apprentissage…", nl: "Trainen…", de: "Training…" }
    recog_not_started: { en: "Training did not start.", fr: "L'apprentissage n'a pas commencé.", nl: "Het trainen is niet begonnen.", de: "Das Training hat nicht begonnen." }
    recog_stopped_early: { en: "Training stopped before the first epoch.", fr: "Apprentissage arrêté avant la première époque.", nl: "Training gestopt vóór de eerste epoch.", de: "Training vor der ersten Epoche gestoppt." }
    recog_stopped_read: { en: "Training stopped. Reading the strip…", fr: "Apprentissage arrêté. Lecture de la bande…", nl: "Training gestopt. Strook wordt gelezen…", de: "Training gestoppt. Streifen wird gelesen…" }
    recog_scoring_stopped: { en: "Scoring stopped.", fr: "Notation arrêtée.", nl: "Scoren gestopt.", de: "Bewertung gestoppt." }
    recog_not_read: { en: "The strip could not be read.", fr: "La bande n'a pas pu être lue.", nl: "De strook kon niet worden gelezen.", de: "Der Streifen konnte nicht gelesen werden." }
    recog_opened_fail: { en: "Opened {name}. The strip could not be read.", fr: "{name} ouvert. La bande n'a pas pu être lue.", nl: "{name} geopend. De strook kon niet worden gelezen.", de: "{name} geöffnet. Der Streifen konnte nicht gelesen werden." }
    recog_opened: { en: "Opened {name}. Paint a hole and some paper, then train.", fr: "{name} ouvert. Peignez un trou et du papier, puis apprenez.", nl: "{name} geopend. Schilder een gat en wat papier, en train dan.", de: "{name} geöffnet. Malen Sie ein Loch und etwas Papier, dann trainieren Sie." }
    recog_could_not_open: { en: "Could not open {name}.", fr: "Impossible d'ouvrir {name}.", nl: "Kan {name} niet openen.", de: "{name} konnte nicht geöffnet werden." }
    recog_scale_line: { en: "Scale {name} · {n} tracks · {view} view.", fr: "Gamme {name} · {n} pistes · vue {view}.", nl: "Schaal {name} · {n} sporen · weergave {view}.", de: "Skala {name} · {n} Spuren · Ansicht {view}." }
    recog_view_inverted: { en: "inverted", fr: "inversée", nl: "omgekeerd", de: "umgekehrt" }
    recog_view_upright: { en: "upright", fr: "droite", nl: "rechtop", de: "aufrecht" }
    recog_open_scale: { en: "Open scale", fr: "Ouvrir une gamme", nl: "Schaal openen", de: "Skala öffnen" }
    recog_scale_failed: { en: "The scale could not be opened.", fr: "La gamme n'a pas pu être ouverte.", nl: "De schaal kon niet worden geopend.", de: "Die Skala konnte nicht geöffnet werden." }
    recog_save_title: { en: "Save book", fr: "Enregistrer le carton d'orgue", nl: "Boek opslaan", de: "Buch speichern" }
    recog_saved: { en: "Saved {n} holes to {path}.", fr: "{n} trous enregistrés dans {path}.", nl: "{n} gaten opgeslagen in {path}.", de: "{n} Löcher gespeichert in {path}." }
    recog_save_failed: { en: "The book could not be saved.", fr: "Le carton d'orgue n'a pas pu être enregistré.", nl: "Het boek kon niet worden opgeslagen.", de: "Das Buch konnte nicht gespeichert werden." }
    recog_removed: { en: "Removed one hole. {n} remain.", fr: "Un trou retiré. Il en reste {n}.", nl: "Eén gat verwijderd. {n} blijven over.", de: "Ein Loch entfernt. {n} bleiben." }
    recog_read: { en: "Read {n} holes.", fr: "{n} trous lus.", nl: "{n} gaten gelezen.", de: "{n} Löcher gelesen." }
    recog_read_f1: { en: "Read {n} holes. F1 {f1}.", fr: "{n} trous lus. F1 {f1}.", nl: "{n} gaten gelezen. F1 {f1}.", de: "{n} Löcher gelesen. F1 {f1}." }
    recog_stamped: { en: "Stamped {n} hole pixels from the truth book.", fr: "{n} pixels de trou tamponnés depuis le carton d'orgue de référence.", nl: "{n} gatpixels gestempeld uit het waarheidsboek.", de: "{n} Lochpixel aus dem Referenzbuch gestempelt." }
    recog_marked: { en: "Marked {n} unmarked track pixels as paper.", fr: "{n} pixels de piste non marqués marqués comme papier.", nl: "{n} ongemarkeerde spoorpixels als papier gemarkeerd.", de: "{n} unmarkierte Spurpixel als Papier markiert." }
    recog_cleared: { en: "Labels cleared. Paint a hole and some paper, then train.", fr: "Étiquettes effacées. Peignez un trou et du papier, puis apprenez.", nl: "Labels gewist. Schilder een gat en wat papier, en train dan.", de: "Markierungen gelöscht. Malen Sie ein Loch und etwas Papier, dann trainieren Sie." }
    recog_not_track: { en: "That row is not on a track.", fr: "Cette ligne n'est pas sur une piste.", nl: "Die rij ligt niet op een spoor.", de: "Diese Zeile liegt nicht auf einer Spur." }
    recog_moved: { en: "Moved a hole. {n} in the book.", fr: "Trou déplacé. {n} dans le carton d'orgue.", nl: "Gat verplaatst. {n} in het boek.", de: "Loch verschoben. {n} im Buch." }
    recog_added: { en: "Added a hole. {n} in the book.", fr: "Trou ajouté. {n} dans le carton d'orgue.", nl: "Gat toegevoegd. {n} in het boek.", de: "Loch hinzugefügt. {n} im Buch." }
    recog_f1: { en: "F1  {value}", fr: "F1  {value}", nl: "F1  {value}", de: "F1  {value}" }
    recog_tracks: { en: "{name} · {n} tracks", fr: "{name} · {n} pistes", nl: "{name} · {n} sporen", de: "{name} · {n} Spuren" }
    recog_carton_line: { en: "{name} · {scale} · {n} tracks", fr: "{name} · {scale} · {n} pistes", nl: "{name} · {scale} · {n} sporen", de: "{name} · {scale} · {n} Spuren" }
    recog_of: { en: "{matched} of {truth}", fr: "{matched} sur {truth}", nl: "{matched} van {truth}", de: "{matched} von {truth}" }
    recog_score_line: { en: "{f1}   {matched} of {truth}", fr: "{f1}   {matched} sur {truth}", nl: "{f1}   {matched} van {truth}", de: "{f1}   {matched} von {truth}" }
    recog_set_f1: { en: "Set F1  {value}", fr: "F1 de l'ensemble  {value}", nl: "Set-F1  {value}", de: "Satz-F1  {value}" }
    capture_menu: { en: "Book image", fr: "Image de carton", nl: "Boekafbeelding", de: "Buchbild" }
    capture_title: { en: "Video to book image", fr: "Vidéo vers image de carton", nl: "Video naar boekafbeelding", de: "Video zum Buchbild" }
    capture_open: { en: "Open video", fr: "Ouvrir une vidéo", nl: "Video openen", de: "Video öffnen" }
    capture_open_mapping: { en: "Open mapping", fr: "Ouvrir un calage", nl: "Uitsnede openen", de: "Ausschnitt öffnen" }
    capture_save_mapping: { en: "Save mapping", fr: "Enregistrer le calage", nl: "Uitsnede opslaan", de: "Ausschnitt speichern" }
    capture_film: { en: "Film", fr: "Film", nl: "Film", de: "Film" }
    capture_film_hint: { en: "Play the film, or use Autodetect, then drag the handles onto what the book should keep.", fr: "Jouez le film, ou utilisez Détection auto, puis glissez les poignées sur ce que le carton d'orgue doit garder.", nl: "Speel de film af, of gebruik Automatisch, en sleep daarna de handvatten naar wat het boek moet behouden.", de: "Spielen Sie den Film ab oder nutzen Sie Automatisch, und ziehen Sie dann die Griffe auf das, was das Buch behalten soll." }
    capture_film_hover: { en: "Scroll zooms, dragging the picture moves it, and dragging a handle places the window.", fr: "La molette zoome, glisser l'image la déplace, et glisser une poignée place la fenêtre.", nl: "Scrollen zoomt, de afbeelding slepen verplaatst haar, en een handvat slepen zet het venster.", de: "Das Rad zoomt, Ziehen verschiebt das Bild, und Ziehen an einem Griff setzt das Fenster." }
    capture_play_hint: { en: "Plays the frames the book keeps, so the film can be watched.", fr: "Joue les images que le carton d'orgue garde, pour voir le film.", nl: "Speelt de beelden af die het boek bewaart, zodat de film te volgen is.", de: "Spielt die Bilder ab, die das Buch behält, damit der Film zu sehen ist." }
    capture_playing: { en: "The film is moving. Stop leaves it on this frame.", fr: "Le film avance. Arrêter le laisse sur cette image.", nl: "De film beweegt. Stoppen laat hem op dit beeld staan.", de: "Der Film läuft. Stopp lässt ihn auf diesem Bild stehen." }
    capture_stop_hint: { en: "Stops on this frame and shows the whole book strip.", fr: "Arrête sur cette image et montre toute la bande du carton d'orgue.", nl: "Stopt op dit beeld en toont de hele boekstrook.", de: "Stoppt auf diesem Bild und zeigt den ganzen Buchstreifen." }
    capture_rewind_hint: { en: "Returns to the first frame.", fr: "Revient à la première image.", nl: "Gaat terug naar het eerste beeld.", de: "Geht zum ersten Bild zurück." }
    capture_autodetect: { en: "Autodetect", fr: "Détection auto", nl: "Automatisch", de: "Automatisch" }
    capture_autodetect_hint: { en: "Places origin, travel, and width from the carton motion, then measures the overlap on the warped frames. Drag the handles to correct them.", fr: "Place l'origine, l'avancement et la largeur d'après le mouvement du carton d'orgue, puis mesure le chevauchement sur les images redressées. Glissez les poignées pour les corriger.", nl: "Zet oorsprong, verschuiving en breedte volgens de beweging van het boek, en meet daarna de overlap op de rechtgezette beelden. Sleep de handvatten om ze te corrigeren.", de: "Setzt Ursprung, Vorschub und Breite nach der Bewegung des Buchs und misst danach die Überlappung auf den ausgerichteten Bildern. Ziehen Sie die Griffe, um sie zu korrigieren." }
    capture_autodetect_need: { en: "Open a video with at least two kept frames.", fr: "Ouvrez une vidéo avec au moins deux images gardées.", nl: "Open een video met minstens twee bewaarde beelden.", de: "Öffnen Sie ein Video mit mindestens zwei behaltenen Bildern." }
    capture_autodetected: { en: "Handles placed from the carton motion. Drag them to correct.", fr: "Poignées placées d'après le mouvement du carton d'orgue. Glissez-les pour les corriger.", nl: "Handvatten geplaatst volgens de beweging van het boek. Sleep ze om te corrigeren.", de: "Griffe nach der Bewegung des Buchs gesetzt. Ziehen Sie sie, um sie zu korrigieren." }
    capture_autodetect_failed: { en: "The handles could not be placed. {err}", fr: "Les poignées n'ont pas pu être placées. {err}", nl: "De handvatten konden niet worden geplaatst. {err}", de: "Die Griffe konnten nicht gesetzt werden. {err}" }
    capture_strip: { en: "Book strip", fr: "Bande du carton d'orgue", nl: "Boekstrook", de: "Buchstreifen" }
    capture_strip_hint: { en: "The whole carton, assembled from the kept frames. Drag to pan. The line is this frame.", fr: "Le carton entier, assemblé à partir des images gardées. Glissez pour le parcourir. Le trait est cette image.", nl: "Het hele boek, samengevoegd uit de bewaarde beelden. Sleep om te verschuiven. De lijn is dit beeld.", de: "Das ganze Buch, zusammengesetzt aus den behaltenen Bildern. Ziehen verschiebt es. Die Linie ist dieses Bild." }
    capture_strip_working: { en: "Building the carton.", fr: "Construction du carton.", nl: "Het boek wordt opgebouwd.", de: "Das Buch wird aufgebaut." }
    capture_strip_progress: { en: "Building the carton. {done} of {total}.", fr: "Construction du carton. {done} sur {total}.", nl: "Het boek wordt opgebouwd. {done} van {total}.", de: "Das Buch wird aufgebaut. {done} von {total}." }
    capture_join: { en: "Join", fr: "Jonction", nl: "Aansluiting", de: "Anschluss" }
    capture_join_hint: { en: "The current frame laid over the next. Drag until the holes meet.", fr: "L'image courante posée sur la suivante. Glissez jusqu'à ce que les trous se rejoignent.", nl: "Het huidige beeld over het volgende. Sleep tot de gaten samenvallen.", de: "Das aktuelle Bild über dem nächsten. Ziehen Sie, bis die Löcher zusammenfallen." }
    capture_join_drag_hint: { en: "Drag to slide the next frame until the holes coincide.", fr: "Glissez pour faire coulisser l'image suivante jusqu'à ce que les trous coïncident.", nl: "Sleep om het volgende beeld te verschuiven tot de gaten samenvallen.", de: "Ziehen Sie, um das nächste Bild zu verschieben, bis die Löcher zusammenfallen." }
    capture_join_empty: { en: "The join appears here after two kept frames.", fr: "La jonction apparaît ici après deux images gardées.", nl: "De aansluiting verschijnt hier na twee bewaarde beelden.", de: "Der Anschluss erscheint hier nach zwei behaltenen Bildern." }
    capture_join_focus: { en: "Focus join", fr: "Focus jonction", nl: "Aansluiting focussen", de: "Anschluss fokussieren" }
    capture_join_leave: { en: "Leave focus", fr: "Quitter le focus", nl: "Focus verlaten", de: "Fokus verlassen" }
    capture_join_focus_hint: { en: "The shared band fills this view. Drag until the holes meet.", fr: "La bande commune remplit cette vue. Glissez jusqu'à ce que les trous se rejoignent.", nl: "De gedeelde strook vult deze weergave. Sleep tot de gaten samenvallen.", de: "Der gemeinsame Streifen füllt diese Ansicht. Ziehen Sie, bis die Löcher zusammenfallen." }
    capture_overlap_down: { en: "−1 px", fr: "−1 px", nl: "−1 px", de: "−1 px" }
    capture_overlap_up: { en: "+1 px", fr: "+1 px", nl: "+1 px", de: "+1 px" }
    capture_fit_holes: { en: "Fit to holes", fr: "Caler sur les trous", nl: "Op gaten zetten", de: "An Löcher anpassen" }
    capture_fit_holes_hint: { en: "Moves origin and width so the first and last hole rows sit on the first and last tracks.", fr: "Déplace l'origine et la largeur pour que la première et la dernière rangée de trous tombent sur la première et la dernière piste.", nl: "Verplaatst oorsprong en breedte zodat de eerste en laatste gatenrij op het eerste en laatste spoor vallen.", de: "Verschiebt Ursprung und Breite, damit die erste und letzte Lochreihe auf der ersten und letzten Spur liegen." }
    capture_fit_two: { en: "Fit two holes", fr: "Caler deux trous", nl: "Twee gaten zetten", de: "Zwei Löcher setzen" }
    capture_fit_two_hint: { en: "Click a hole on the first track, then a hole on the last track.", fr: "Cliquez un trou de la première piste, puis un trou de la dernière piste.", nl: "Klik een gat op het eerste spoor, daarna een gat op het laatste spoor.", de: "Klicken Sie ein Loch auf der ersten Spur, dann ein Loch auf der letzten Spur." }
    capture_fit_first: { en: "Click a hole on the first track.", fr: "Cliquez un trou de la première piste.", nl: "Klik een gat op het eerste spoor.", de: "Klicken Sie ein Loch auf der ersten Spur." }
    capture_fit_last: { en: "Click a hole on the last track.", fr: "Cliquez un trou de la dernière piste.", nl: "Klik een gat op het laatste spoor.", de: "Klicken Sie ein Loch auf der letzten Spur." }
    capture_fit_need: { en: "Choose an instrument and open a video first.", fr: "Choisissez d'abord un instrument et ouvrez une vidéo.", nl: "Kies eerst een instrument en open een video.", de: "Wählen Sie zuerst ein Instrument und öffnen Sie ein Video." }
    capture_fit_failed: { en: "The holes could not be fitted to the tracks. Drag Width, or click two holes.", fr: "Les trous n'ont pas pu être calés sur les pistes. Glissez Largeur, ou cliquez deux trous.", nl: "De gaten konden niet op de sporen worden gezet. Sleep Breedte, of klik twee gaten.", de: "Die Löcher konnten nicht auf die Spuren gesetzt werden. Ziehen Sie Breite, oder klicken Sie zwei Löcher." }
    capture_fitted: { en: "Origin and width fitted to the tracks. Drag the handles to correct them.", fr: "Origine et largeur calées sur les pistes. Glissez les poignées pour les corriger.", nl: "Oorsprong en breedte op de sporen gezet. Sleep de handvatten om ze te corrigeren.", de: "Ursprung und Breite auf die Spuren gesetzt. Ziehen Sie die Griffe, um sie zu korrigieren." }
    capture_grid_focus: { en: "Focus grid", fr: "Focus grille", nl: "Raster focussen", de: "Raster fokussieren" }
    capture_grid_focus_hint: { en: "The film fills this view, with the tracks on the capture window. Drag the handles until the holes sit on the tracks.", fr: "Le film remplit cette vue, avec les pistes sur la fenêtre de prise. Glissez les poignées jusqu'à ce que les trous tombent sur les pistes.", nl: "De film vult deze weergave, met de sporen op het opnamevenster. Sleep de handvatten tot de gaten op de sporen vallen.", de: "Der Film füllt diese Ansicht, mit den Spuren auf dem Aufnahmefenster. Ziehen Sie die Griffe, bis die Löcher auf den Spuren liegen." }
    capture_window: { en: "Window", fr: "Fenêtre", nl: "Venster", de: "Fenster" }
    capture_window_hint: { en: "Origin, travel, and width. Flip swaps which edge is the top of the strip.", fr: "Origine, avancement et largeur. Retourner échange le bord qui est en haut de la bande.", nl: "Oorsprong, verschuiving en breedte. Omkeren wisselt welke rand bovenaan de strook staat.", de: "Ursprung, Vorschub und Breite. Wenden tauscht, welche Kante oben auf dem Streifen liegt." }
    capture_flip: { en: "Flip", fr: "Retourner", nl: "Omkeren", de: "Wenden" }
    capture_origin: { en: "Origin", fr: "Origine", nl: "Oorsprong", de: "Ursprung" }
    capture_travel: { en: "Travel", fr: "Avancement", nl: "Verschuiving", de: "Vorschub" }
    capture_width_handle: { en: "Width", fr: "Largeur", nl: "Breedte", de: "Breite" }
    capture_scale: { en: "Scale and advance", fr: "Gamme et avancement", nl: "Schaal en verschuiving", de: "Skala und Vorschub" }
    capture_scale_hint: { en: "Compare the advance with the window length, then choose the instrument.", fr: "Comparez l'avancement avec la longueur de la fenêtre, puis choisissez l'instrument.", nl: "Vergelijk de verschuiving met de lengte van het venster, en kies daarna het instrument.", de: "Vergleichen Sie den Vorschub mit der Fensterlänge, und wählen Sie dann das Instrument." }
    capture_advance_need_video: { en: "Open a video to compare the advance with the window.", fr: "Ouvrez une vidéo pour comparer l'avancement avec la fenêtre.", nl: "Open een video om de verschuiving met het venster te vergelijken.", de: "Öffnen Sie ein Video, um den Vorschub mit dem Fenster zu vergleichen." }
    capture_advance_fit: { en: "Window {travel} px · advance {advance} px · shared {shared} px", fr: "Fenêtre {travel} px · avancement {advance} px · commun {shared} px", nl: "Venster {travel} px · verschuiving {advance} px · gedeeld {shared} px", de: "Fenster {travel} px · Vorschub {advance} px · gemeinsam {shared} px" }
    capture_advance_fit_mm: { en: "Window {travel} mm · advance {advance} mm · shared {shared} mm", fr: "Fenêtre {travel} mm · avancement {advance} mm · commun {shared} mm", nl: "Venster {travel} mm · verschuiving {advance} mm · gedeeld {shared} mm", de: "Fenster {travel} mm · Vorschub {advance} mm · gemeinsam {shared} mm" }
    capture_advance_gap: { en: "The advance is {advance} px and the window is {travel} px. Lower the overlap, or drag Travel farther, so the frames meet.", fr: "L'avancement fait {advance} px et la fenêtre {travel} px. Baissez le chevauchement, ou éloignez Avancement, pour que les images se rejoignent.", nl: "De verschuiving is {advance} px en het venster {travel} px. Verlaag de overlap, of sleep Verschuiving verder, zodat de beelden elkaar raken.", de: "Der Vorschub ist {advance} px und das Fenster {travel} px. Verringern Sie die Überlappung, oder ziehen Sie Vorschub weiter, damit die Bilder sich treffen." }
    capture_gap_write: { en: "The frames leave a gap. Lower the overlap, or drag Travel farther.", fr: "Les images laissent un trou. Baissez le chevauchement, ou éloignez Avancement.", nl: "De beelden laten een gat. Verlaag de overlap, of sleep Verschuiving verder.", de: "Die Bilder lassen eine Lücke. Verringern Sie die Überlappung, oder ziehen Sie Vorschub weiter." }
    capture_instrument: { en: "Instrument", fr: "Instrument", nl: "Instrument", de: "Instrument" }
    capture_frame_step: { en: "Frame step (frames)", fr: "Pas d'image (images)", nl: "Beeldstap (beelden)", de: "Bildabstand (Bilder)" }
    capture_overlap: { en: "Overlap (px)", fr: "Chevauchement (px)", nl: "Overlap (px)", de: "Überlappung (px)" }
    capture_detect: { en: "Detect overlap", fr: "Détecter le chevauchement", nl: "Overlap detecteren", de: "Überlappung erkennen" }
    capture_detect_hint: { en: "Measures several pairs of kept frames, keeps the middle advance, then sharpens the join.", fr: "Mesure plusieurs paires d'images gardées, garde l'avancement du milieu, puis affine la jonction.", nl: "Meet verscheidene paren bewaarde beelden, houdt de middelste verschuiving, en verscherpt daarna de aansluiting.", de: "Misst mehrere Paare behaltener Bilder, behält den mittleren Vorschub und schärft danach den Anschluss." }
    capture_detect_need: { en: "Open a video with at least two kept frames.", fr: "Ouvrez une vidéo avec au moins deux images gardées.", nl: "Open een video met minstens twee bewaarde beelden.", de: "Öffnen Sie ein Video mit mindestens zwei behaltenen Bildern." }
    capture_detected: { en: "Advance set to {px} px, the middle of {n} pairs ({min} to {max} px).", fr: "Avancement réglé à {px} px, le milieu de {n} paires ({min} à {max} px).", nl: "Verschuiving gezet op {px} px, het midden van {n} paren ({min} tot {max} px).", de: "Vorschub auf {px} px gesetzt, die Mitte von {n} Paaren ({min} bis {max} px)." }
    capture_advance_spread: { en: "Pairs ranged from {min} to {max} px ({n} measured).", fr: "Les paires allaient de {min} à {max} px ({n} mesurées).", nl: "De paren liepen van {min} tot {max} px ({n} gemeten).", de: "Die Paare lagen zwischen {min} und {max} px ({n} gemessen)." }
    capture_speed: { en: "Carton speed {speed} px per sample", fr: "Vitesse du carton {speed} px par échantillon", nl: "Boeksnelheid {speed} px per monster", de: "Buchgeschwindigkeit {speed} px je Probe" }
    capture_detect_failed: { en: "The advance could not be measured. {err}", fr: "L'avancement n'a pas pu être mesuré. {err}", nl: "De verschuiving kon niet worden gemeten. {err}", de: "Der Vorschub konnte nicht gemessen werden. {err}" }
    capture_write: { en: "Write book image", fr: "Écrire l'image de carton", nl: "Boekafbeelding schrijven", de: "Buchbild schreiben" }
    capture_no_video: { en: "Open a video first.", fr: "Ouvrez d'abord une vidéo.", nl: "Open eerst een video.", de: "Öffnen Sie zuerst ein Video." }
    capture_waiting: { en: "Waiting for the first frame.", fr: "En attente de la première image.", nl: "Wachten op het eerste beeld.", de: "Warten auf das erste Bild." }
    capture_no_instrument: { en: "Choose an instrument.", fr: "Choisissez un instrument.", nl: "Kies een instrument.", de: "Wählen Sie ein Instrument." }
    capture_no_instruments: { en: "There is no instrument in the folder.", fr: "Il n'y a pas d'instrument dans le dossier.", nl: "Er is geen instrument in de map.", de: "Im Ordner ist kein Instrument." }
    capture_reduce: { en: "The strip is {px} pixels tall. Reduce it to 800 before writing?", fr: "La bande fait {px} pixels de haut. La réduire à 800 avant d'écrire ?", nl: "De strook is {px} pixels hoog. Terugbrengen naar 800 voor het schrijven?", de: "Der Streifen ist {px} Pixel hoch. Vor dem Schreiben auf 800 verkleinern?" }
    capture_reduce_yes: { en: "Reduce to 800", fr: "Réduire à 800", nl: "Terugbrengen naar 800", de: "Auf 800 verkleinern" }
    capture_reduce_no: { en: "Keep this height", fr: "Garder cette hauteur", nl: "Deze hoogte houden", de: "Diese Höhe behalten" }
    capture_cancel: { en: "Cancel", fr: "Annuler", nl: "Annuleren", de: "Abbrechen" }
    capture_cancelled: { en: "Writing cancelled. The partial file was removed.", fr: "Écriture annulée. Le fichier partiel a été retiré.", nl: "Schrijven geannuleerd. Het onvolledige bestand is verwijderd.", de: "Schreiben abgebrochen. Die unvollständige Datei wurde entfernt." }
    capture_preview_empty: { en: "The strip appears here after the first frame.", fr: "La bande apparaît ici après la première image.", nl: "De strook verschijnt hier na het eerste beeld.", de: "Der Streifen erscheint hier nach dem ersten Bild." }
    capture_open_prompt: { en: "Open a video to place the window.", fr: "Ouvrez une vidéo pour placer la fenêtre.", nl: "Open een video om het venster te plaatsen.", de: "Öffnen Sie ein Video, um das Fenster zu setzen." }
    capture_frame: { en: "Frame {n} of {total}", fr: "Image {n} sur {total}", nl: "Beeld {n} van {total}", de: "Bild {n} von {total}" }
    capture_status: { en: "Tile side {px} px · {mm} mm/px · {length} mm", fr: "Côté de tuile {px} px · {mm} mm/px · {length} mm", nl: "Tegelzijde {px} px · {mm} mm/px · {length} mm", de: "Kachelseite {px} px · {mm} mm/px · {length} mm" }
    capture_writing: { en: "Writing frame {n} of {total}.", fr: "Écriture de l'image {n} sur {total}.", nl: "Beeld {n} van {total} wordt geschreven.", de: "Bild {n} von {total} wird geschrieben." }
    capture_wrote: { en: "Wrote {name} and opened an empty book.", fr: "{name} écrit, et un carton vide est ouvert.", nl: "{name} geschreven en een leeg boek geopend.", de: "{name} geschrieben und ein leeres Buch geöffnet." }
    capture_codec: { en: "This video is {codec}. Open an H.264 file.", fr: "Cette vidéo est {codec}. Ouvrez un fichier H.264.", nl: "Deze video is {codec}. Open een H.264-bestand.", de: "Dieses Video ist {codec}. Öffnen Sie eine H.264-Datei." }
    capture_video_failed: { en: "The video could not be read. {err}", fr: "La vidéo n'a pas pu être lue. {err}", nl: "De video kon niet worden gelezen. {err}", de: "Das Video konnte nicht gelesen werden. {err}" }
    capture_saved: { en: "Saved the window next to {name}.", fr: "Fenêtre enregistrée à côté de {name}.", nl: "Venster opgeslagen naast {name}.", de: "Fenster neben {name} gespeichert." }
    capture_write_failed: { en: "The book image could not be written. {err}", fr: "L'image de carton n'a pas pu être écrite. {err}", nl: "De boekafbeelding kon niet worden geschreven. {err}", de: "Das Buchbild konnte nicht geschrieben werden. {err}" }
    capture_mapping_failed: { en: "The mapping could not be read. {err}", fr: "Le calage n'a pas pu être lu. {err}", nl: "De uitsnede kon niet worden gelezen. {err}", de: "Der Ausschnitt konnte nicht gelesen werden. {err}" }
}

#[cfg(test)]
mod tests {
    use super::{fill, text, Language, ROWS};

    fn placeholders(template: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut rest = template;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('}') else {
                break;
            };
            found.push(&after[..end]);
            rest = &after[end + 1..];
        }
        found.sort_unstable();
        found
    }

    #[test]
    fn every_language_has_the_same_placeholders() {
        for (english, french, dutch, german) in ROWS {
            let expected = placeholders(english);
            assert_eq!(placeholders(french), expected, "{english}");
            assert_eq!(placeholders(dutch), expected, "{english}");
            assert_eq!(placeholders(german), expected, "{english}");
        }
    }

    #[test]
    fn every_message_is_written() {
        for (english, french, dutch, german) in ROWS {
            assert!(!english.is_empty());
            assert!(!french.is_empty());
            assert!(!dutch.is_empty());
            assert!(!german.is_empty());
        }
    }

    #[test]
    fn language_codes_roundtrip_in_catalog_order() {
        let codes: Vec<_> = Language::ALL
            .iter()
            .map(|language| language.code())
            .collect();
        assert_eq!(codes.as_slice(), Language::CODES.as_slice());
        for code in Language::CODES {
            let language = Language::from_code_str(code).expect(code);
            assert_eq!(language.code(), code);
            assert!(code.parse::<u8>().is_err(), "{code}");
        }
        assert_eq!(Language::from_code_str("EN"), None);
        assert_eq!(Language::from_code_str("es"), None);
    }

    #[test]
    fn locale_tags_pick_the_studio_language() {
        assert_eq!(Language::from_locale("fr-FR"), Some(Language::French));
        assert_eq!(Language::from_locale("FR-be"), Some(Language::French));
        assert_eq!(Language::from_locale("nl_NL"), Some(Language::Dutch));
        assert_eq!(Language::from_locale("de-AT"), Some(Language::German));
        assert_eq!(Language::from_locale("en-GB"), Some(Language::English));
        assert_eq!(Language::from_locale("es-ES"), None);
        assert_eq!(Language::from_locale(""), None);
        assert_eq!(
            Language::from_locales(["es-ES", "fr-BE", "en"]),
            Some(Language::French)
        );
        assert_eq!(Language::from_locales(["es", "it"]), None);
    }

    #[test]
    fn english_keeps_the_status_lines_tests_look_for() {
        let english = text(Language::English);
        assert_eq!(english.opened_book, "Opened {name}.");
        assert_eq!(
            english.no_instrument_named,
            "No instrument named {name} in the repository."
        );
        assert!(english
            .scale_needs_name
            .starts_with("The scale needs a name"));
        assert_eq!(
            fill(english.opened_book, &[("name", "plain.book")]),
            "Opened plain.book."
        );
    }
}
