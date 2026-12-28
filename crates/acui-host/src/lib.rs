// SPDX-License-Identifier: GPL-3.0-only
//! What the setup wizard and the console share about this machine, with no window of their own
//! (Workflow #492 slice B): the MuMu emulators and the ActingCommand installations on it
//! ([`mumu`], [`occupancy`]), an instance's alias ([`alias`]) and the backends an emulator takes
//! ([`backends`]), a game's applications ([`apps`]), child processes ([`child`]) and the root's
//! own Lab run as `Lab-救急` ([`lab`]), with the words both programs say ([`text`]).
//!
//! The modules came out of the wizard as they were; the wizard names them by the same paths
//! (`acui_wizard::alias` and so on), so its behavior does not change.
//!
//! External runners E3: which folders a runner's declaration names and the words of the Lab's rows
//! that change one runner ([`external_runner`]) came out of the console's Settings page
//! (`acui-source` `runner_change`), for the wizard to register a runner during an install; the
//! words of `external-runner inspect` and `external-runner host place` (External runners L2, L3)
//! are there too.

pub mod alias;
pub mod apps;
pub mod backends;
pub mod child;
pub mod digest;
pub mod external_runner;
pub mod key_salt;
pub mod lab;
pub mod mumu;
pub mod occupancy;
pub mod platform;
pub mod text;
pub mod winpath;

pub use text::{Lang, Said};
