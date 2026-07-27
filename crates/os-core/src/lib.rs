//! Domain types and the run event protocol.
//!
//! This crate is the contract between the agent and every client of it — the
//! Tauri desktop shell today, a headless server and mobile client later. It
//! therefore holds no I/O and depends on no transport. Everything here is
//! `serde`-serializable and shaped for a JSON wire.

pub mod event;
pub mod paper;
pub mod run;

pub use event::{DoneReason, Envelope, RunEvent, ToolCallId};
pub use paper::{Author, Candidate, ExternalIds, PaperRef};
pub use run::{Act, RunId, StartRun};
