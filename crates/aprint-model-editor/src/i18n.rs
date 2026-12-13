//! Copy for the model editor, in English, French, Dutch, and German.

use aprint_pipeline::{BlockName, Issue, Line};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    English,
    French,
    Dutch,
    German,
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        match code {
            "fr" => Self::French,
            "nl" => Self::Dutch,
            "de" => Self::German,
            _ => Self::English,
        }
    }
}

pub struct Text {
    pub title: &'static str,
    pub menu_file: &'static str,
    pub palette: &'static str,
    pub palette_hint: &'static str,
    pub empty: &'static str,
    pub console: &'static str,
    pub clear: &'static str,
    pub run: &'static str,
    pub stop: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    pub copy: &'static str,
    pub cut: &'static str,
    pub paste: &'static str,
    pub remove: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub actual: &'static str,
    pub new: &'static str,
    pub new_blank: &'static str,
    pub new_midi: &'static str,
    pub new_book: &'static str,
    pub open: &'static str,
    pub save: &'static str,
    pub block_midi: &'static str,
    pub block_concentrator: &'static str,
    pub block_distributor: &'static str,
    pub block_midi_distributor: &'static str,
    pub block_open: &'static str,
    pub block_terminal: &'static str,
    pub block_script: &'static str,
    pub port_file: &'static str,
    pub port_events: &'static str,
    pub port_book: &'static str,
    pub port_midi: &'static str,
    pub config_title: &'static str,
    pub config_hint: &'static str,
    pub midi_hint: &'static str,
    pub apply: &'static str,
    pub cancel: &'static str,
    pub fill_template: &'static str,
    pub scale: &'static str,
    pub instrument: &'static str,
    pub not_set: &'static str,
    pub no_folder: &'static str,
    pub repository: &'static str,
    pub repository_hint: &'static str,
    pub repository_set: &'static str,
    pub first_note: &'static str,
    pub last_note: &'static str,
    pub channels: &'static str,
    pub channels_hint: &'static str,
    pub name: &'static str,
    pub type_label: &'static str,
    pub entry: &'static str,
    pub value: &'static str,
    pub browse: &'static str,
    pub file_path_hint: &'static str,
    pub book_path_hint: &'static str,
    pub script: &'static str,
    pub script_hint: &'static str,
    pub replace_title: &'static str,
    pub replace_body: &'static str,
    pub replace: &'static str,
    pub saved: &'static str,
    pub opened_file: &'static str,
    pub link_refused: &'static str,
    pub execute_model: &'static str,
    pub error_in_model: &'static str,
    pub model_has_errors: &'static str,
    pub start: &'static str,
    pub executing: &'static str,
    pub executed: &'static str,
    pub end: &'static str,
    pub duration: &'static str,
    pub cancelled: &'static str,
    pub stored: &'static str,
    pub input_unconnected: &'static str,
    pub not_configured: &'static str,
    pub no_instrument: &'static str,
    pub instrument_missing: &'static str,
    pub type_text: &'static str,
    pub type_integer: &'static str,
    pub type_decimal: &'static str,
    pub type_bool: &'static str,
    pub type_scale: &'static str,
    pub type_book: &'static str,
    pub type_book_or_holes: &'static str,
    pub type_book_or_holes_hint: &'static str,
    pub type_file: &'static str,
    pub type_holes: &'static str,
    pub type_midi: &'static str,
}

macro_rules! text {
    ($($field:ident: [$en:literal, $fr:literal, $nl:literal, $de:literal],)*) => {
        const EN: Text = Text { $($field: $en,)* };
        const FR: Text = Text { $($field: $fr,)* };
        const NL: Text = Text { $($field: $nl,)* };
        const DE: Text = Text { $($field: $de,)* };
    };
}

text! {
    title: ["Model Editor", "Éditeur de modèle", "Modelbewerker", "Modelleditor"],
    menu_file: ["File", "Fichier", "Bestand", "Datei"],
    palette: ["Standard", "Standard", "Standaard", "Standard"],
    palette_hint: ["Drag a block onto the graph.", "Glissez un bloc sur le graphe.", "Sleep een blok naar de graaf.", "Ziehen Sie einen Block auf den Graphen."],
    empty: ["Drag a block from Standard onto the graph.", "Glissez un bloc de Standard sur le graphe.", "Sleep een blok uit Standaard naar de graaf.", "Ziehen Sie einen Block aus Standard auf den Graphen."],
    console: ["Execution Console", "Console d'exécution", "Uitvoeringsconsole", "Ausführungskonsole"],
    clear: ["Clear", "Effacer", "Wissen", "Leeren"],
    run: ["Run", "Exécuter", "Uitvoeren", "Ausführen"],
    stop: ["Stop", "Arrêter", "Stoppen", "Stopp"],
    undo: ["Undo", "Annuler", "Ongedaan maken", "Rückgängig"],
    redo: ["Redo", "Rétablir", "Opnieuw", "Wiederholen"],
    copy: ["Copy", "Copier", "Kopiëren", "Kopieren"],
    cut: ["Cut", "Couper", "Knippen", "Ausschneiden"],
    paste: ["Paste", "Coller", "Plakken", "Einfügen"],
    remove: ["Remove", "Retirer", "Verwijderen", "Entfernen"],
    zoom_in: ["Zoom in", "Zoom avant", "Inzoomen", "Vergrößern"],
    zoom_out: ["Zoom out", "Zoom arrière", "Uitzoomen", "Verkleinern"],
    actual: ["Actual size", "Taille réelle", "Ware grootte", "Originalgröße"],
    new: ["New", "Nouveau", "Nieuw", "Neu"],
    new_blank: ["Blank graph", "Graphe vide", "Lege graaf", "Leerer Graph"],
    new_midi: ["MIDI file", "Fichier MIDI", "MIDI-bestand", "MIDI-Datei"],
    new_book: ["Change a book", "Modifier un carton d'orgue", "Een boek wijzigen", "Ein Buch ändern"],
    open: ["Open…", "Ouvrir…", "Openen…", "Öffnen…"],
    save: ["Save…", "Enregistrer…", "Opslaan…", "Speichern…"],
    block_midi: ["Midi File Reading", "Lecture d'un fichier MIDI", "MIDI-bestand lezen", "MIDI-Datei lesen"],
    block_concentrator: ["Concentrator", "Concentrateur", "Concentrator", "Konzentrator"],
    block_distributor: ["Distributor", "Distributeur", "Verdeler", "Verteiler"],
    block_midi_distributor: ["Midi Distributor", "Distributeur MIDI", "MIDI-verdeler", "MIDI-Verteiler"],
    block_open: ["Open VirtualBook in Frame", "Ouvrir le carton d'orgue dans une fenêtre", "Virtueel boek in een venster openen", "Virtuelles Buch in einem Fenster öffnen"],
    block_terminal: ["Terminal", "Terminal", "Terminal", "Terminal"],
    block_script: ["Script Box", "Boîte de script", "Scriptvak", "Skriptfeld"],
    port_file: ["File", "Fichier", "Bestand", "Datei"],
    port_events: ["Events", "Événements", "Gebeurtenissen", "Ereignisse"],
    port_book: ["Virtual Book", "Carton d'orgue virtuel", "Virtueel boek", "Virtuelles Buch"],
    port_midi: ["Midi In", "Entrée MIDI", "MIDI-in", "MIDI-Eingang"],
    config_title: ["Block", "Bloc", "Blok", "Block"],
    config_hint: ["These settings choose the ports on the block.", "Ces réglages choisissent les ports du bloc.", "Deze instellingen bepalen de poorten van het blok.", "Diese Angaben legen die Anschlüsse des Blocks fest."],
    midi_hint: ["The file arrives on the input. This block does not open a window.", "Le fichier arrive sur l'entrée. Ce bloc n'ouvre pas de fenêtre.", "Het bestand komt binnen op de ingang. Dit blok opent geen venster.", "Die Datei kommt am Eingang an. Dieser Block öffnet kein Fenster."],
    apply: ["Apply", "Appliquer", "Toepassen", "Übernehmen"],
    cancel: ["Cancel", "Annuler", "Annuleren", "Abbrechen"],
    fill_template: ["Fill template", "Remplir le modèle", "Sjabloon invullen", "Vorlage einsetzen"],
    scale: ["Scale", "Gamme", "Schaal", "Skala"],
    instrument: ["Instrument", "Instrument", "Instrument", "Instrument"],
    not_set: ["Not set", "Non défini", "Niet ingesteld", "Nicht gesetzt"],
    no_folder: ["Set the repository to choose one.", "Indiquez le dépôt pour en choisir un.", "Stel het archief in om er een te kiezen.", "Legen Sie den Bestand fest, um eines zu wählen."],
    repository: ["Repository", "Dépôt", "Archief", "Bestand"],
    repository_hint: ["Folder of scales and instruments. Leave it empty to use the scales the application already supplies.", "Dossier des gammes et des instruments. Laissez vide pour utiliser les gammes déjà fournies par l'application.", "Map met schalen en instrumenten. Laat leeg om de schalen te gebruiken die de toepassing al levert.", "Ordner der Skalen und Instrumente. Leer lassen, um die Skalen zu nutzen, die die Anwendung schon liefert."],
    repository_set: ["Repository {name}.", "Dépôt : {name}.", "Archief: {name}.", "Bestand: {name}."],
    first_note: ["First note", "Première note", "Eerste noot", "Erste Note"],
    last_note: ["Last note", "Dernière note", "Laatste noot", "Letzte Note"],
    channels: ["Channels", "Canaux", "Kanalen", "Kanäle"],
    channels_hint: ["Comma-separated numbers. Leave this empty to keep every channel.", "Nombres séparés par des virgules. Laissez vide pour garder tous les canaux.", "Getallen gescheiden door komma's. Laat leeg om elk kanaal te houden.", "Kommagetrennte Zahlen. Leer lassen, um jeden Kanal zu behalten."],
    name: ["Name", "Nom", "Naam", "Name"],
    type_label: ["Type", "Type", "Type", "Typ"],
    entry: ["Entry", "Entrée", "Ingang", "Eingang"],
    value: ["Value", "Valeur", "Waarde", "Wert"],
    browse: ["Browse…", "Parcourir…", "Bladeren…", "Durchsuchen…"],
    file_path_hint: ["Type a path, or browse to fill in the full path.", "Saisissez un chemin, ou parcourez pour insérer le chemin complet.", "Typ een pad, of blader om het volledige pad in te vullen.", "Geben Sie einen Pfad ein, oder durchsuchen Sie, um den vollständigen Pfad einzusetzen."],
    book_path_hint: ["Type a .book path, or browse to fill in the full path. Run loads that book.", "Saisissez un chemin .book, ou parcourez pour insérer le chemin complet. L'exécution charge ce carton d'orgue.", "Typ een .book-pad, of blader om het volledige pad in te vullen. Uitvoeren laadt dat boek.", "Geben Sie einen .book-Pfad ein, oder durchsuchen Sie, um den vollständigen Pfad einzusetzen. Ausführen lädt dieses Buch."],
    script: ["Script", "Script", "Script", "Skript"],
    script_hint: ["Lua: ports() names the ports, and run(inputs) returns the outputs by name.", "Lua : ports() nomme les ports, et run(inputs) renvoie les sorties par nom.", "Lua: ports() benoemt de poorten, en run(inputs) geeft de uitgangen op naam terug.", "Lua: ports() benennt die Anschlüsse, und run(inputs) gibt die Ausgänge mit Namen zurück."],
    replace_title: ["Replace the file?", "Remplacer le fichier ?", "Bestand vervangen?", "Datei ersetzen?"],
    replace_body: ["{name} already exists. Replace it?", "{name} existe déjà. Le remplacer ?", "{name} bestaat al. Vervangen?", "{name} ist schon da. Ersetzen?"],
    replace: ["Replace", "Remplacer", "Vervangen", "Ersetzen"],
    saved: ["Saved {name}.", "Enregistré : {name}.", "Opgeslagen: {name}.", "Gespeichert: {name}."],
    opened_file: ["Opened {name}.", "Ouvert : {name}.", "Geopend: {name}.", "Geöffnet: {name}."],
    link_refused: ["That link is not allowed. Use an output and a matching input on two blocks.", "Ce lien n'est pas permis. Reliez une sortie à une entrée compatible, sur deux blocs.", "Die koppeling mag niet. Gebruik een uitgang en een passende ingang op twee blokken.", "Diese Verbindung ist nicht zulässig. Verbinden Sie einen Ausgang mit einem passenden Eingang an zwei Blöcken."],
    execute_model: ["Execute the Model", "Exécuter le modèle", "Het model uitvoeren", "Modell ausführen"],
    error_in_model: ["ERROR IN Model >> {text}", "ERREUR dans le modèle >> {text}", "FOUT in model >> {text}", "FEHLER im Modell >> {text}"],
    model_has_errors: ["The model still has errors. Complete the blocks, then run it again.", "Le modèle a encore des erreurs. Complétez les blocs, puis exécutez-le à nouveau.", "Het model heeft nog fouten. Maak de blokken af en voer het opnieuw uit.", "Das Modell hat noch Fehler. Vervollständigen Sie die Blöcke und führen Sie es erneut aus."],
    start: ["Start Model execution", "Début de l'exécution du modèle", "Start van de modeluitvoering", "Start der Modellausführung"],
    executing: ["Executing {label}", "Exécution de {label}", "{label} uitvoeren", "{label} wird ausgeführt"],
    executed: ["Step {label} executed", "Étape {label} exécutée", "Stap {label} uitgevoerd", "Schritt {label} ausgeführt"],
    end: ["End Model execution", "Fin de l'exécution du modèle", "Einde van de modeluitvoering", "Ende der Modellausführung"],
    duration: ["Model executed in {seconds} s", "Modèle exécuté en {seconds} s", "Model uitgevoerd in {seconds} s", "Modell ausgeführt in {seconds} s"],
    cancelled: ["User Cancel the job", "L'exécution a été annulée.", "De uitvoering is geannuleerd.", "Die Ausführung wurde abgebrochen."],
    stored: ["No book window is attached. The book was kept.", "Aucune fenêtre du carton d'orgue n'est reliée. Le carton d'orgue a été conservé.", "Er is geen boekvenster gekoppeld. Het boek is bewaard.", "Kein Buchfenster ist verbunden. Das Buch wurde behalten."],
    input_unconnected: ["Parameter {port} in {block} is not connected", "Le paramètre {port} de {block} n'est pas relié", "Parameter {port} in {block} is niet verbonden", "Parameter {port} in {block} ist nicht verbunden"],
    not_configured: ["Step {block} is not configured", "L'étape {block} n'est pas configurée", "Stap {block} is niet ingesteld", "Schritt {block} ist nicht konfiguriert"],
    no_instrument: ["no instrument selected", "aucun instrument choisi", "geen instrument gekozen", "kein Instrument gewählt"],
    instrument_missing: ["instrument {name} not found", "instrument {name} introuvable", "instrument {name} niet gevonden", "Instrument {name} nicht gefunden"],
    type_text: ["Text", "Texte", "Tekst", "Text"],
    type_integer: ["Integer", "Entier", "Geheel getal", "Ganzzahl"],
    type_decimal: ["Decimal", "Décimal", "Decimaal", "Dezimalzahl"],
    type_bool: ["Yes or no", "Oui ou non", "Ja of nee", "Ja oder nein"],
    type_scale: ["Scale", "Gamme", "Schaal", "Skala"],
    type_book: ["Book", "Carton d'orgue", "Boek", "Buch"],
    type_book_or_holes: ["Book or holes", "Carton d'orgue ou trous", "Boek of gaten", "Buch oder Löcher"],
    type_book_or_holes_hint: ["Accepts a book or a list of holes.", "Accepte un carton d'orgue ou une liste de trous.", "Accepteert een boek of een lijst met gaten.", "Nimmt ein Buch oder eine Liste von Löchern an."],
    type_file: ["File", "Fichier", "Bestand", "Datei"],
    type_holes: ["Holes", "Trous", "Gaten", "Löcher"],
    type_midi: ["MIDI", "MIDI", "MIDI", "MIDI"],
}

pub fn text(language: Language) -> &'static Text {
    match language {
        Language::English => &EN,
        Language::French => &FR,
        Language::Dutch => &NL,
        Language::German => &DE,
    }
}

pub fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in pairs {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

pub fn block_label(text: &Text, block: &BlockName) -> String {
    match block {
        BlockName::MidiFile => text.block_midi.into(),
        BlockName::Concentrator { scale } if scale.is_empty() => text.block_concentrator.into(),
        BlockName::Concentrator { scale } => format!("{}-{scale}", text.block_concentrator),
        BlockName::Distributor { scale } if scale.is_empty() => text.block_distributor.into(),
        BlockName::Distributor { scale } => format!("{}-{scale}", text.block_distributor),
        BlockName::MidiDistributor => text.block_midi_distributor.into(),
        BlockName::OpenBook => text.block_open.into(),
        BlockName::Terminal { name } if name.is_empty() => text.block_terminal.into(),
        BlockName::Terminal { name } => name.clone(),
        BlockName::Script { label } if label.is_empty() => text.block_script.into(),
        BlockName::Script { label } => label.clone(),
    }
}

pub fn port_label(text: &Text, label: &str) -> String {
    match label {
        "File" => text.port_file.into(),
        "Events" => text.port_events.into(),
        "Virtual Book" => text.port_book.into(),
        "Midi In" => text.port_midi.into(),
        other => other.to_string(),
    }
}

pub fn console_line(language: Language, line: &Line) -> String {
    let text = text(language);
    match line {
        Line::ExecuteModel => text.execute_model.into(),
        Line::Issue(issue) => fill(text.error_in_model, &[("text", &issue_text(text, issue))]),
        Line::ModelHasErrors => text.model_has_errors.into(),
        Line::Start => text.start.into(),
        Line::Executing(block) => fill(text.executing, &[("label", &block_label(text, block))]),
        Line::Executed(block) => fill(text.executed, &[("label", &block_label(text, block))]),
        Line::Printed(printed) => printed.clone(),
        Line::End { .. } => text.end.into(),
        Line::Failed { message, .. } => failure(text, message),
        Line::Cancelled => text.cancelled.into(),
        Line::StoredBook => text.stored.into(),
    }
}

pub fn duration_line(language: Language, seconds: f64) -> String {
    fill(
        text(language).duration,
        &[("seconds", &format!("{seconds:.2}"))],
    )
}

fn issue_text(text: &Text, issue: &Issue) -> String {
    match issue {
        Issue::InputUnconnected { port, block } => fill(
            text.input_unconnected,
            &[
                ("port", &port_label(text, port)),
                ("block", &block_label(text, block)),
            ],
        ),
        Issue::NotConfigured { block } => {
            fill(text.not_configured, &[("block", &block_label(text, block))])
        }
        Issue::NoInstrument { .. } => text.no_instrument.into(),
    }
}

fn failure(text: &Text, message: &str) -> String {
    if let Some(name) = message
        .strip_prefix("instrument ")
        .and_then(|rest| rest.strip_suffix(" not found"))
    {
        return fill(text.instrument_missing, &[("name", name)]);
    }
    message.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_lines_match_the_model_editor_report() {
        let issue = Issue::InputUnconnected {
            port: "Virtual Book".into(),
            block: BlockName::OpenBook,
        };
        assert_eq!(
            console_line(Language::English, &Line::Issue(issue)),
            "ERROR IN Model >> Parameter Virtual Book in Open VirtualBook in Frame is not connected"
        );
        assert_eq!(
            console_line(
                Language::English,
                &Line::Issue(Issue::NoInstrument {
                    block: BlockName::OpenBook,
                })
            ),
            "ERROR IN Model >> no instrument selected"
        );
        assert_eq!(
            duration_line(Language::English, 1.2),
            "Model executed in 1.20 s"
        );
        assert_eq!(
            console_line(Language::English, &Line::Cancelled),
            "User Cancel the job"
        );
    }

    #[test]
    fn every_language_uses_the_same_placeholders() {
        let rows = [&EN, &FR, &NL, &DE];
        let fields: Vec<fn(&Text) -> &str> = vec![
            |text| text.replace_body,
            |text| text.saved,
            |text| text.opened_file,
            |text| text.repository_set,
            |text| text.error_in_model,
            |text| text.executing,
            |text| text.executed,
            |text| text.duration,
            |text| text.input_unconnected,
            |text| text.not_configured,
            |text| text.instrument_missing,
        ];
        for field in fields {
            let english = placeholders(field(&EN));
            for row in &rows[1..] {
                assert_eq!(placeholders(field(row)), english, "{}", field(row));
            }
        }
        for row in &rows {
            assert!(!row.title.is_empty());
            assert!(!row.run.is_empty());
        }
    }

    fn placeholders(template: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut rest = template;
        while let Some(start) = rest.find('{') {
            let Some(end) = rest[start + 1..].find('}') else {
                break;
            };
            names.push(rest[start + 1..start + 1 + end].to_string());
            rest = &rest[start + 1 + end + 1..];
        }
        names.sort();
        names
    }
}
