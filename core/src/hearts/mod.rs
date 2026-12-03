//! Hearts: the 2001 `MSHearts` rules, deal and computer players, matching
//! the original binary decompile for byte-for-byte behaviour. The measured
//! window is 534x448 (the original under wine), the pass rotates
//! left/right/across/hold per hand, and the point pile is shown face-up
//! between hands. Board painting and the window live in the other modules.
//!
//! Provenance: rules, texts, timings and the deal come from decompiled
//! `mshearts.exe` (see the person's MECHANICS.md for every address); the
//! measured geometry comes from captures of the original running under
//! wine and is marked provisional until checked against real Windows.

pub mod ai;
pub mod art;
pub mod audio;
pub mod board;
pub mod form;
pub mod menu;
pub mod options;
pub mod quote;
pub mod welcome;
pub mod sheet;
pub mod state;
pub mod game;
pub mod help_catalog;
