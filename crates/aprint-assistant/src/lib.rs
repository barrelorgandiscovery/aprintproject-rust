//! In-studio assistant. The LLM calls the same query, command, and view
//! surface as MCP. This crate does not import egui and does not open a port.

mod client;
mod cursor;
mod digest;
mod facts;
mod knowledge;
mod orchestrator;
mod provider;
mod rag;
mod rig_client;
mod speech;
mod words;

pub use client::{ping, ClientConfig, ClientError, ClientProgress};
pub use facts::{Done, Fact};
pub use orchestrator::{run_turn, StudioTools, TurnEvent, TurnRequest};
pub use provider::Provider;
pub use rag::{context_block, retrieve, scripting_notes};
pub use speech::transcribe;
