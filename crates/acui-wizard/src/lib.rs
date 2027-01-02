// SPDX-License-Identifier: GPL-3.0-only
//! The 0.12 setup wizard's back end (Workflow #429 UI-W2a): it installs one 0.12 Runtime, its
//! Tools and the console from an install set into one new folder, a single-location root
//! (Runtime `contracts/install-cli.md`, "single-location root"), and hands the root to the
//! Runtime's own installer (`adopt`). The window (UI-W2b) and the command line (`acsetup`)
//! share everything here.
//!
//! What the Runtime 0.12.58 has no command for, the wizard does itself, each step checked by a
//! Runtime program afterwards: the first configuration (`actingd check-config`), the cold
//! layout of the standard packages (`actinglab standard-pack check`), the offline emulator
//! discovery (`MuMuManager.exe info -v all`, read only), the vision files (each against its
//! pinned SHA-256) and the first start's pause (a pause the console can lift), set before the
//! instances are bound (the Runtime is then closed, its `config replace` puts them in place, and
//! its next start restores the pause before any instance is prepared). A phone is listed and
//! bound by the root's own Lab (`devices`), which the wizard lays before the install for that
//! alone (`engine::pre_lay_tools`). With neither the developer declaration nor the agent harness
//! ticked, the Tools' two MCP programs are left out and the root is adopted with `--mcp false`,
//! once the set's Lab, laid the same way, said it can (`lab_entry`). An application may be given
//! the folder of an external program the person placed (MAA's): the same Lab places the host the
//! install set carries for its game and attaches the folder to the application once the
//! configuration is in place, before the root is handed over (`runners`); nothing is downloaded.
//! An application may name a standby package too (`standby`, `config`); the window can read the
//! list from a temporary copy of the game and Tools, removing only that copy afterwards.
//!
//! It never writes the console's global settings file, never touches another installation,
//! and never deletes installation files: a failed step stops the install and leaves what it wrote, and
//! says what to stop and remove before the folder is deleted ([`cleanup`]).
//!
//! How long it waits for each program it runs is its own settings file's, `acsetup.toml` beside
//! `acsetup.exe`, which it only reads ([`tuning`]); without the file, the waits it always had.

pub mod archive;
pub mod config;
pub mod console;
pub mod devices;
pub mod engine;
pub mod lab_entry;
pub mod layout;
pub mod log;
pub mod manifest;
pub mod plan;
pub mod root;
pub mod runners;
pub mod runtime;
pub mod set;
pub mod standby;
pub mod tuning;

// What the console shares (Workflow #492 slice B), under the paths the wizard always named.
pub use acui_host::{alias, apps, child, digest, key_salt, mumu, occupancy, platform, text, winpath};

pub use engine::{
    cleanup, install, pre_lay_tools, watchdog_task_said, Done, Event, Failure, LaidFor, Left, PreLaid, PreLayFailure, Request,
    Step,
};
pub use text::{Lang, Said};
