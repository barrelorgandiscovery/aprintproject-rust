//! In-studio assistant. The LLM calls the same query, command, and view
//! surface as MCP. This crate does not import egui and does not open a port.

mod client;
mod cursor;
mod orchestrator;
mod provider;
mod rag;

pub use client::{ping, ClientConfig, ClientError};
pub use orchestrator::{run_turn, TurnEvent, TurnRequest};
pub use provider::Provider;
pub use rag::{context_block, retrieve};
