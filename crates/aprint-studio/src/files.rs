//! Browser file dialogs. The picker cannot block the frame, so the result
//! arrives on the next repaint.

use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;

pub enum Msg {
    Book { name: String, bytes: Vec<u8> },
    Midi { name: String, bytes: Vec<u8> },
    Saved { name: String, as_2010: bool },
    Failed(String),
}

pub struct Port {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Port {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }

    pub fn sender(&self) -> Sender<Msg> {
        self.tx.clone()
    }

    pub fn try_recv(&self) -> Option<Msg> {
        self.rx.try_recv().ok()
    }
}

pub fn begin_open_book(ctx: &egui::Context, tx: Sender<Msg>) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title("Open book")
            .add_filter("Book", &["book"])
            .pick_file()
            .await
        else {
            return;
        };
        let name = handle.file_name();
        let bytes = handle.read().await;
        let _ = tx.send(Msg::Book { name, bytes });
        ctx.request_repaint();
    });
}

pub fn begin_import_midi(ctx: &egui::Context, tx: Sender<Msg>) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title("Import MIDI")
            .add_filter("MIDI", &["mid", "midi", "kar"])
            .pick_file()
            .await
        else {
            return;
        };
        let name = handle.file_name();
        let bytes = handle.read().await;
        let _ = tx.send(Msg::Midi { name, bytes });
        ctx.request_repaint();
    });
}

pub fn begin_save(
    ctx: &egui::Context,
    tx: Sender<Msg>,
    xml: String,
    suggested: String,
    as_2010: bool,
) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let title = if as_2010 { "Save as 2010" } else { "Save book" };
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter("Book", &["book"])
            .set_file_name(&suggested)
            .save_file()
            .await
        else {
            return;
        };
        let name = {
            let raw = handle.file_name();
            if raw.is_empty() {
                suggested
            } else {
                raw
            }
        };
        match handle.write(xml.as_bytes()).await {
            Ok(()) => {
                let _ = tx.send(Msg::Saved { name, as_2010 });
            }
            Err(err) => {
                let _ = tx.send(Msg::Failed(format!("Could not save: {err}")));
            }
        }
        ctx.request_repaint();
    });
}
