// SPDX-License-Identifier: GPL-3.0-only
//! What the setup wizard and the console share about this machine, with no window of their own
//! (Workflow #492 slice B): the MuMu emulators and the ActingCommand installations on it
//! ([`mumu`], [`occupancy`]), an instance's alias ([`alias`]) and the backends an emulator takes
//! ([`backends`]), a game's applications ([`apps`]), child processes ([`child`]) and the root's
//! own Lab run as `Lab-救急` ([`lab`]), with the words both programs say ([`text`]).
//!
//! The modules came out of the wizard as they were; the wizard names them by the same paths
//! (`acui_wizard::alias` and so on), so its behavior does not change.

pub mod alias;
pub mod apps;
pub mod backends;
pub mod child;
pub mod digest;
pub mod key_salt;
pub mod lab;
pub mod mumu;
pub mod occupancy;
pub mod platform;
pub mod text;
pub mod winpath;

pub use text::{Lang, Said};
