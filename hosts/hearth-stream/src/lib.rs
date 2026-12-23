//! Hearth Stream's protocol (docs/HEARTH-STREAM.md). Hearth Link carries it between the two PCs (its own encrypted
//! connection, direct or through its relay), so this layer has no encryption or trust of its own: Hearth Link only
//! lets in a device that's yours (or family's, if that PC allows it).
//!
//! - [`proto`]: the control stream (TCP on the session's base port): one JSON message per frame, 4-byte length first.
//! - [`media`]: the picture and the sound as datagrams (UDP on base + 9 and base + 11), each frame cut into shards
//!   with Reed-Solomon parity, so a few lost datagrams cost nothing.
//! - [`keys`]: the keyboard keys PC Remote Play sends (Windows virtual-key codes, as it always has) as Linux key codes.

//! - [`clock`]: lining up the two PCs' clocks (from Ping and Pong) and timing each frame from the PC's screen to this one.
//! - [`rate`]: how much picture the PC sends, from what the player says arrived.
//! - [`player`]: the player's picture pipeline (shared by PC Remote Play and the CI benchmark, so CI times the real one).

pub mod clock;
pub mod keys;
pub mod media;
pub mod player;
pub mod proto;
pub mod rate;

/// The session's ports from its base (the same layout Hearth Link's tunnel opens: TCP base, UDP base + 9 and + 11).
pub const VIDEO_OFF: u16 = 9;
pub const AUDIO_OFF: u16 = 11;
/// Hearth Link's base for Hearth Stream (hearth-link moonlight.rs STREAM_BASE).
pub const BASE: u16 = 47789;
