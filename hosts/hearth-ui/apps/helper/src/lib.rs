//! Hearth Helper's parts (docs/HELPER.md). So far: [`journal`] (what the helper changed, each change undoable) and
//! [`tools`] (everything the helper can look at or change, one named tool each; only the reading ones yet) and
//! [`connector`] (how the Claude app on this PC uses those tools).

pub mod connector;
pub mod journal;
pub mod tools;

/// Steam's own files, read the way Hearth Proton Manager reads them (its steam.rs: one source, shared by path).
#[allow(dead_code)]
#[path = "../../proton-manager/src/steam.rs"]
pub mod steam;
