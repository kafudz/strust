#![forbid(unsafe_code)]

//! Strust library target: terminal core, VT parser, renderer and app shell,
//! shared by the `Strust` binary (`src/main.rs`) and the fuzz targets in
//! `fuzz/`.
//!
//! This crate forbids `unsafe` in its own code (`#![forbid(unsafe_code)]`);
//! that guarantee covers only this crate — platform dependencies (winit,
//! x11rb, portable-pty, arboard, swash) contain unsafe code internally.

pub mod app;
pub mod config;
pub mod parser;
pub mod pty;
pub mod render;
pub mod terminal;
