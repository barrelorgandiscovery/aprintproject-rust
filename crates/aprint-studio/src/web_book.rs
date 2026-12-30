//! Example book named by the page query, fetched beside the studio.

use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use wasm_bindgen_futures::spawn_local;

use crate::example_book::{example_book_name, example_book_url};

pub enum Msg {
    Book { name: String, bytes: Vec<u8> },
    Failed { name: String, err: String },
}

pub struct Port {
    rx: Receiver<Msg>,
}

impl Port {
    /// Starts a fetch when the page query names a public example book.
    pub fn start(ctx: &egui::Context) -> Option<Self> {
        let raw = query_book()?;
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        match example_book_name(&raw) {
            Some(name) => {
                let name = name.to_string();
                spawn_local(async move {
                    let url = example_book_url(&name);
                    match crate::web_library::fetch_bytes(&url).await {
                        Ok(bytes) => deliver(&ctx, &tx, Msg::Book { name, bytes }),
                        Err(err) => deliver(&ctx, &tx, Msg::Failed { name, err }),
                    }
                });
            }
            None => {
                deliver(
                    &ctx,
                    &tx,
                    Msg::Failed {
                        name: raw,
                        err: "the book name is not a public example file".into(),
                    },
                );
            }
        }
        Some(Self { rx })
    }

    pub fn try_recv(&self) -> Option<Msg> {
        self.rx.try_recv().ok()
    }
}

fn query_book() -> Option<String> {
    let window = web_sys::window()?;
    let search = window.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get("book").filter(|name| !name.is_empty())
}

fn deliver(ctx: &egui::Context, tx: &Sender<Msg>, msg: Msg) {
    let _ = tx.send(msg);
    ctx.request_repaint();
}
