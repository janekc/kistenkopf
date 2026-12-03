//! Boxhead: 2Play Rooms — a faithful Rust rewrite.
//!
//! * [`sim`]: headless deterministic simulation (no rendering dependencies).
//! * [`maps`]: room layouts extracted from the original SWF.
//! * [`render`], [`input`], [`audio`], [`app`]: the macroquad front-end.

// Geometry helpers take plain coordinates; key set-up reads best field by field.
#![allow(clippy::too_many_arguments, clippy::field_reassign_with_default)]

pub mod app;
pub mod audio;
pub mod input;
pub mod maps;
pub mod render;
pub mod sim;
