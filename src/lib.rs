//! Shared library for the Display Console project: protocol, backend (TCP
//! server, discovery, screen capture, update check), persistence (SQLite)
//! and the console's UI model. Both binaries (`display-console` and
//! `display-viewer`) and the integration test link against this crate.

pub mod backend;
pub mod db;
pub mod model;
pub mod protocol;
pub mod theme;
pub mod widgets;
