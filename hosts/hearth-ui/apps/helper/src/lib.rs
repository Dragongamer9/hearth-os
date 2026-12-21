//! Hearth Helper's parts (docs/HELPER.md). So far: [`journal`] (what the helper changed, each change undoable) and
//! [`tools`] (everything the helper can look at or change, one named tool each; the changing ones only when the person allows), [`connector`]
//! (how the Claude app on this PC uses those tools) and [`claude_setup`] (adds that connector to Claude's settings).

pub mod ai_setup;
/// Let ChatGPT control this PC: one switch for everything Claude has here (Settings › Hearth › AI › ChatGPT).
pub mod chatgpt_control;
pub mod claude_setup;
pub mod connector;
pub mod journal;
pub mod tools;

/// Steam's own files, read the way Hearth Proton Manager reads them (its steam.rs: one source, shared by path).
#[allow(dead_code)]
#[path = "../../proton-manager/src/steam.rs"]
pub mod steam;
