//! Shipped instrument bundles fetched from the page.

use std::sync::mpsc::{self, Receiver, Sender};

use aprint_repository::MemoryLibrary;
use eframe::egui;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};

pub enum Msg {
    Bundle { name: String, bytes: Vec<u8> },
    Done,
    Failed { err: String },
}

pub struct Port {
    rx: Receiver<Msg>,
}

impl Port {
    pub fn start(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        spawn_local(async move {
            if let Err(err) = load_shipped(&tx, &ctx).await {
                deliver(&ctx, &tx, Msg::Failed { err });
            }
        });
        Self { rx }
    }

    pub fn try_recv(&self) -> Option<Msg> {
        self.rx.try_recv().ok()
    }
}

async fn load_shipped(tx: &Sender<Msg>, ctx: &egui::Context) -> Result<(), String> {
    let index = fetch_text("repository/index.json").await?;
    let names = bundle_names(&index)?;
    for name in names {
        let url = format!("repository/{name}");
        let bytes = fetch_bytes(&url).await?;
        deliver(ctx, tx, Msg::Bundle { name, bytes });
    }
    deliver(ctx, tx, Msg::Done);
    Ok(())
}

fn bundle_names(index: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(index).map_err(|err| format!("repository/index.json: {err}"))?;
    let Some(list) = value.get("bundles").and_then(|item| item.as_array()) else {
        return Err("repository/index.json has no bundles list".into());
    };
    let mut names = Vec::new();
    for item in list {
        let Some(name) = item.as_str() else {
            return Err("repository/index.json bundle names must be strings".into());
        };
        if name.contains('/') || name.contains('\\') || name.contains("..") {
            return Err(format!("repository bundle name is not a file name: {name}"));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

async fn fetch_text(url: &str) -> Result<String, String> {
    let response = fetch_response(url).await?;
    let text = JsFuture::from(response.text().map_err(js_err)?)
        .await
        .map_err(js_err)?;
    text.as_string()
        .ok_or_else(|| format!("{url} did not return text"))
}

pub(crate) async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let response = fetch_response(url).await?;
    let buffer = JsFuture::from(response.array_buffer().map_err(js_err)?)
        .await
        .map_err(js_err)?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

async fn fetch_response(url: &str) -> Result<web_sys::Response, String> {
    let window = web_sys::window().ok_or_else(|| "the page has no window".to_string())?;
    let value = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(js_err)?;
    let response: web_sys::Response = value
        .dyn_into()
        .map_err(|_| format!("{url} did not return a response"))?;
    if !response.ok() {
        return Err(format!("{url} returned {}", response.status()));
    }
    Ok(response)
}

fn deliver(ctx: &egui::Context, tx: &Sender<Msg>, msg: Msg) {
    let _ = tx.send(msg);
    ctx.request_repaint();
}

fn js_err(err: wasm_bindgen::JsValue) -> String {
    err.as_string()
        .or_else(|| {
            js_sys::JSON::stringify(&err)
                .ok()
                .and_then(|text| text.as_string())
        })
        .unwrap_or_else(|| format!("{err:?}"))
}

pub fn apply_bundle(library: &mut MemoryLibrary, name: &str, bytes: Vec<u8>) -> Result<(), String> {
    library
        .insert_bundle(name, bytes)
        .map(|_| ())
        .map_err(|err| err.to_string())
}
