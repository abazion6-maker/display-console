//! Shared library for the Display Console project: protocol, audio
//! loopback/playback, backend (TCP server, discovery, screen capture,
//! update check), persistence (SQLite) and the console's UI model.

pub mod audio;
pub mod backend;
pub mod db;
pub mod model;
pub mod protocol;
pub mod theme;
pub mod widgets;
